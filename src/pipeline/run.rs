use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result};
use tracing::{info, warn};

//use crate::ebi::EBI_MAX_REQUESTS_PER_SECOND;
use crate::parsing::{
    parse_accession_list, parse_exclude_list, parse_idmapping, parse_sample_variants,
};
use crate::shared_types::{EnsemblId, UniProtCanonId};
use crate::uniprot::{
    UniProtEntries, fetch_uniprot_entries, load_uniprot_xml, log_unresolved_accessions,
};
use crate::util::RetryConfig;
use crate::variant::Variant;

use super::{
    ensembl_entries::handle_unmapped_transcripts,
    mapping::{ensembl_fallback_candidates, extend_with_mapped_accessions},
    uniprot_entries::{EntryContext, process_entries},
};

/// Everything `run` needs, as resolved from the command line.
pub(crate) struct RunOptions {
    pub(crate) ensure_accessions: Option<PathBuf>,
    pub(crate) sample_variants: Option<PathBuf>,
    pub(crate) ensembl_idmapping: Option<PathBuf>,
    pub(crate) exclude_accessions: Option<PathBuf>,
    pub(crate) output: PathBuf,
    /// Local UniProt XML (optionally gzipped); primary source of entries.
    pub(crate) uniprot_xml: Option<PathBuf>,
    /// Query the UniProt API for accessions missing from `uniprot_xml`.
    pub(crate) uniprot_api_fallback: bool,
    /// Local Ensembl peptide FASTA (optionally gzipped); primary source of
    /// sequences for transcripts without a UniProt mapping.
    pub(crate) ensembl_fasta: Option<PathBuf>,
    /// Query the Ensembl API for transcripts missing from `ensembl_fasta`.
    pub(crate) ensembl_api_fallback: bool,
    //pub(crate) source_types: Vec<String>,
    pub(crate) retry_config: RetryConfig,
    //pub(crate) ebi_variants_enabled: bool,
    pub(crate) uniprot_variants_enabled: bool,
}

pub(crate) async fn run(opts: RunOptions) -> Result<()> {
    let retry_config = &opts.retry_config;
    warn_about_missing_inputs(&opts);

    // 1. Parse inputs; a missing input counts as empty
    let mut accessions: Vec<UniProtCanonId> = match &opts.ensure_accessions {
        Some(path) => parse_accession_list(path)?,
        None => Vec::new(),
    };
    let global_sample_variants: HashMap<EnsemblId, Vec<Variant>> = match &opts.sample_variants {
        Some(path) => parse_sample_variants(path)?,
        None => HashMap::new(),
    };

    // 2. Parse id mapping (EnsemblId -> UniProtCanonId) and extend accessions
    let id_mapping: HashMap<EnsemblId, Vec<UniProtCanonId>> = match &opts.ensembl_idmapping {
        Some(path) => parse_idmapping(path)?,
        None => HashMap::new(),
    };
    extend_with_mapped_accessions(&mut accessions, global_sample_variants.keys(), &id_mapping);

    // The exclude list applies to both the ensured accessions and the XML file.
    let excluded: HashSet<UniProtCanonId> = match &opts.exclude_accessions {
        Some(path) => parse_exclude_list(path)?,
        None => HashSet::new(),
    };
    if !excluded.is_empty() {
        accessions.retain(|id| !excluded.contains(id));
    }

    // 3. Load every UniProt entry of the XML file; accessions from the list
    //    (and id mapping) that the file lacks are fetched from the API if
    //    enabled, and logged otherwise.
    //    Reading the XML is synchronous and blocks this runtime thread while
    //    it runs. That is fine: no other async work has been started yet.
    let mut uniprot_entries = match &opts.uniprot_xml {
        Some(path) => load_uniprot_xml(path, &excluded)?,
        None => UniProtEntries::default(),
    };
    let missing = uniprot_entries.missing(&accessions);
    let unresolved = if opts.uniprot_api_fallback && !missing.is_empty() {
        info!(
            "{} required accessions not in the UniProt XML, querying the UniProt API",
            missing.len()
        );
        let fetched = fetch_uniprot_entries(&missing, retry_config).await;
        uniprot_entries.add_fetched(missing, fetched)
    } else {
        missing
    };
    log_unresolved_accessions(&unresolved, opts.uniprot_api_fallback);

    // 4. One output entry per UniProt entry; each consumes the sample-variant
    //    ENSTs it cross-references.
    let sample_variants = Arc::new(global_sample_variants);
    let ctx = EntryContext {
        sample_variants: Arc::clone(&sample_variants),
        /*
        source_types: Arc::new(opts.source_types.clone()),
        retry_config: *retry_config,
        ebi_rate_limiter: RateLimiter::per_second(EBI_MAX_REQUESTS_PER_SECOND),
        ebi_client: reqwest::Client::new(),
        ebi_variants_enabled: opts.ebi_variants_enabled,
        */
        uniprot_variants_enabled: opts.uniprot_variants_enabled,
    };

    // The output is created only now, once every input has been read and every
    // entry loaded, and the entries go into a temporary file next to it that is
    // renamed into place once all of them are written: a run that fails from
    // here on cannot destroy the previous result at `--output`.
    let temp_output = temporary_output_path(&opts.output);
    let mut out: Box<dyn Write> =
        Box::new(File::create(&temp_output).with_context(|| {
            format!("failed to create output file '{}'", opts.output.display())
        })?);

    // async not strictly required: kept to potentially re-enable ebi variant fetching
    let written = async {
        let consumed_ensts = process_entries(&mut *out, uniprot_entries.into_vec(), ctx).await?;

        // 5. Sample-variant ENSTs not consumed by any UniProt entry → synthetic
        //    entries from the Ensembl FASTA, then the API if enabled. Nothing the
        //    id mapping ties only to excluded accessions is included.
        let unmapped_enst_ids = ensembl_fallback_candidates(
            sample_variants.keys(),
            &id_mapping,
            &consumed_ensts,
            &excluded,
        );

        handle_unmapped_transcripts(
            &mut *out,
            unmapped_enst_ids,
            &sample_variants,
            opts.ensembl_fasta.as_deref(),
            opts.ensembl_api_fallback,
            retry_config,
        )
        .await
    }
    .await;

    // `File` is unbuffered, so everything written above is already in the file;
    // dropping closes it before it is renamed.
    drop(out);
    match written {
        Ok(()) => fs::rename(&temp_output, &opts.output)
            .with_context(|| format!("failed to write output file '{}'", opts.output.display())),
        Err(e) => {
            // The run failed: discard the half-written file rather than rename
            // it over whatever `--output` held before.
            let _ = fs::remove_file(&temp_output);
            Err(e)
        }
    }
}

/// Path of the temporary file the output is built in before being renamed into
/// place: in the same directory as `output`, so the rename stays within one
/// filesystem, and suffixed with the process id, so that concurrent runs
/// writing to the same `--output` do not share one temporary file.
fn temporary_output_path(output: &Path) -> PathBuf {
    let mut path = output.as_os_str().to_os_string();
    path.push(format!(".{}.tmp", std::process::id()));
    PathBuf::from(path)
}

/// Warns once per missing input, so a run that writes little or nothing
/// explains why. Missing inputs are not errors: each simply counts as empty.
fn warn_about_missing_inputs(opts: &RunOptions) {
    if opts.ensure_accessions.is_none() {
        warn!("no --ensure-accessions given: only entries of the UniProt XML are written");
    }
    if opts.ensembl_idmapping.is_none() {
        warn!("no --ensembl-idmapping given: no accessions are derived from sample-variant ENSTs");
    }
    match (&opts.uniprot_xml, opts.uniprot_api_fallback) {
        (None, false) => warn!(
            "no --uniprot-xml or --uniprot-api-fallback given: no UniProt entries are written"
        ),
        (None, true) => {
            warn!("no --uniprot-xml given: all UniProt entries are fetched from the UniProt API")
        }
        (Some(_), _) => {}
    }
    if opts.sample_variants.is_none() {
        warn!("no --sample-variants given: only UniProt variants are written");
    }
}

#[cfg(test)]
#[path = "tests/test_run.rs"]
mod tests;
