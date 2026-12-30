use clap::Parser;

use super::*;

fn parse(extra: &[&str]) -> Cli {
    let args = ["enst2uniprot-mapper", "--output", "out.txt"];
    Cli::try_parse_from(args.iter().chain(extra)).expect("valid arguments")
}

#[test]
fn defaults_keep_apis_off() {
    let cli = parse(&[]);
    assert!(!cli.uniprot_api_fallback);
    assert!(!cli.ensembl_api_fallback);
    assert!(cli.include_uniprot_variants);
    assert_eq!(cli.log_dir.to_str(), Some("logs"));
    assert_eq!(cli.api_max_attempts, DEFAULT_MAX_ATTEMPTS);
}

#[test]
fn boolean_options_work_as_bare_flags() {
    let cli = parse(&[
        "--uniprot-api-fallback",
        "--ensembl-api-fallback",
        "--include-uniprot-variants",
    ]);
    assert!(cli.uniprot_api_fallback && cli.ensembl_api_fallback && cli.include_uniprot_variants);
}

#[test]
fn boolean_options_take_explicit_values() {
    let cli = parse(&[
        "--include-uniprot-variants=false",
        "--uniprot-api-fallback=true",
    ]);
    assert!(!cli.include_uniprot_variants);
    assert!(cli.uniprot_api_fallback);
}

#[test]
fn input_files_are_optional_paths() {
    let cli = parse(&["--uniprot-xml", "sprot.xml.gz", "--ensembl-fasta", "pep.fa"]);
    assert_eq!(cli.uniprot_xml.unwrap().to_str(), Some("sprot.xml.gz"));
    assert_eq!(cli.ensembl_fasta.unwrap().to_str(), Some("pep.fa"));
}

#[test]
fn only_the_output_is_required() {
    let cli = parse(&[]);
    assert_eq!(cli.output.to_str(), Some("out.txt"));
    assert!(cli.ensure_accessions.is_none() && cli.ensembl_idmapping.is_none());
    assert!(cli.uniprot_xml.is_none() && cli.sample_variants.is_none());
    assert!(Cli::try_parse_from(["enst2uniprot-mapper"]).is_err());
}

#[test]
fn api_max_attempts_is_limited_to_1_through_20() {
    assert_eq!(parse(&["--api-max-attempts", "20"]).api_max_attempts, 20);
    for bad in ["0", "21"] {
        let args = [
            "enst2uniprot-mapper",
            "--output",
            "o",
            "--api-max-attempts",
            bad,
        ];
        assert!(Cli::try_parse_from(args).is_err(), "{bad}");
    }
}

#[test]
fn version_is_the_one_in_cargo_toml() {
    let err = match Cli::try_parse_from(["enst2uniprot-mapper", "--version"]) {
        Ok(_) => panic!("--version must not parse into a run"),
        Err(err) => err,
    };
    assert_eq!(err.kind(), clap::error::ErrorKind::DisplayVersion);
    assert_eq!(
        err.to_string(),
        format!("enst2uniprot-mapper {}\n", env!("CARGO_PKG_VERSION"))
    );
}
