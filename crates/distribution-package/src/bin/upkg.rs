use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::PathBuf;
use universo_distribution_package::{
    create_package_archive, ApplicationDescriptor, PackageProfile,
};
use universo_metahub_contract::MetahubManifest;

const APPLICATION_ID: &str = "org.universo.collections.desktop";
const PACKAGE_ID: &str = "org.universo.collections.package";

fn main() {
    if let Err(message) = run() {
        eprintln!("{message}");
        std::process::exit(2);
    }
}

fn run() -> Result<(), String> {
    let mut arguments = env::args().skip(1);
    let profile = match arguments.next().as_deref() {
        Some("distribution") => PackageProfile::Distribution,
        Some("metahub-only") => PackageProfile::MetahubOnly,
        _ => return Err(usage()),
    };
    let metahub_path = arguments.next().map(PathBuf::from).ok_or_else(usage)?;
    let output_path = arguments.next().map(PathBuf::from).ok_or_else(usage)?;
    if arguments.next().is_some() {
        return Err(usage());
    }

    let metahub_bytes = fs::read(&metahub_path)
        .map_err(|error| format!("cannot read {}: {error}", metahub_path.display()))?;
    let metahub_document =
        std::str::from_utf8(&metahub_bytes).map_err(|error| error.to_string())?;
    let metahub = MetahubManifest::parse(metahub_document).map_err(|error| error.to_string())?;
    let application = if profile == PackageProfile::Distribution {
        let mut labels = BTreeMap::from([
            ("en".to_owned(), "Collections".to_owned()),
            ("ru".to_owned(), "Управление коллекциями".to_owned()),
        ]);
        labels
            .entry(metahub.default_locale.clone())
            .or_insert_with(|| "Collections".to_owned());
        Some(ApplicationDescriptor {
            schema_version: 1,
            id: APPLICATION_ID.to_owned(),
            metahub_id: metahub.metahub_id.clone(),
            metahub_revision: metahub.revision.clone(),
            labels,
        })
    } else {
        None
    };
    let archive = create_package_archive(
        PACKAGE_ID,
        &metahub.revision,
        profile,
        &metahub_bytes,
        application,
    )
    .map_err(|error| error.to_string())?;
    fs::write(&output_path, &archive)
        .map_err(|error| format!("cannot write {}: {error}", output_path.display()))?;
    println!(
        "created {} package {} ({}) at {} ({} bytes)",
        match profile {
            PackageProfile::Distribution => "distribution",
            PackageProfile::MetahubOnly => "metahub-only",
        },
        PACKAGE_ID,
        metahub.revision,
        output_path.display(),
        archive.len()
    );
    Ok(())
}

fn usage() -> String {
    "usage: upkg <distribution|metahub-only> <metahub.json> <output.upkg>".to_owned()
}
