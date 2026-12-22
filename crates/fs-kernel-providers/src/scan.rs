//! One reading of the system folder of the modules. Pattern: Reader (files in, one [`ProviderTable`] out).

use std::collections::BTreeMap;
use std::path::Path;

use capnp::message::ReaderOptions;
use fs_kernel_trusted_path::{SystemPlaces, plain_name};
use fs_kernel_types::describe::TypeRegistry;
use fs_kernel_types::types_capnp::type_catalog::describe_results;

use crate::table::{ProviderTable, Refused, Why};

/// The biggest `types.bin` read (the border of the host).
const MAX_BYTES: u64 = 256 * 1024;

/// The traversal border of the message: 256 KiB of bytes are 32768 words (a message cannot say more than the file holds, twice).
const TRAVERSAL_LIMIT_WORDS: usize = 64 * 1024;

pub(crate) fn scan(modules: Option<&Path>, places: &SystemPlaces) -> ProviderTable {
    let mut claims: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut refused = Vec::new();
    let mut folders = Vec::new();
    if let Some(modules) = modules {
        match std::fs::read_dir(modules) {
            Ok(entries) => {
                for entry in entries {
                    match entry {
                        Ok(e) => folders.push(e.path()),
                        Err(_) => refused.push(Refused::Listing),
                    }
                }
            }
            Err(_) => refused.push(Refused::Listing),
        }
    }
    folders.sort();
    for folder in folders {
        let module = folder
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        // hidden folders are work of the package manager, no modules (as the host does)
        if module.starts_with('.') {
            continue;
        }
        match kinds(&folder, &module, places) {
            Ok(named) => {
                for kind in named {
                    claims.entry(kind).or_default().push(module.clone());
                }
            }
            Err(why) => refused.push(Refused::Folder { module, why }),
        }
    }
    ProviderTable::from_claims(claims, refused)
}

/// The kinds the folder names; none without a `types.bin`.
fn kinds(folder: &Path, module: &str, places: &SystemPlaces) -> Result<Vec<String>, Why> {
    // a plain file in the modules folder is no module
    if std::fs::symlink_metadata(folder).is_ok_and(|m| m.is_file()) {
        return Ok(Vec::new());
    }
    if !plain_name(module) {
        return Err(Why::BadName);
    }
    let file = folder.join("catalog").join("types.bin");
    let Some(bytes) = places.read(folder, &file, MAX_BYTES).map_err(Why::File)? else {
        return Ok(Vec::new());
    };
    let registry = decode(&bytes).map_err(|e| Why::Damaged(e.to_string()))?;
    Ok(registry.iter().map(|d| d.name.clone()).collect())
}

fn decode(mut bytes: &[u8]) -> capnp::Result<TypeRegistry> {
    let mut options = ReaderOptions::new();
    options.traversal_limit_in_words(Some(TRAVERSAL_LIMIT_WORDS));
    let message = capnp::serialize::read_message(&mut bytes, options)?;
    let types = message
        .get_root::<describe_results::Reader<'_>>()?
        .get_types()?;
    TypeRegistry::read(types)
}
