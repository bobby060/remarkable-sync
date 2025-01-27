use reqwest::Client;
use serde_json;

use crate::api::types::*;
use crate::api::*;

use std::collections::HashMap;

use std::fs;

// Top level functions called by the CLI

pub async fn setup(code: &str, target_path: &str) {
    let client = Client::new();

    println!("Getting token");
    let token = get_token(&client, code).await.unwrap();
    let root_key = get_root(&client, &token).await.unwrap();
    println!("Building index...");
    let index = build_index(&client, root_key.clone(), &token).await;
    let fs_map = build_fs_map(&index);

    let mut config = Config::new(token, root_key, target_path.to_string());
    config.save();

    println!("Writing index and fs_map to disk...");

    fs::write("index.json", serde_json::to_string(&index).unwrap()).unwrap();
    fs::write("fs_map.json", serde_json::to_string(&fs_map).unwrap()).unwrap();

    if target_path != "" {
        println!("Pulling all files...");
        pull_all_files().await;
        config.last_update_ts = chrono::Utc::now().timestamp();
    }

    config.save();
}

pub async fn get(remarkable_path: &str, destination_path: &str) {
    let client = Client::new();
    let token = refresh_token(&client).await.unwrap();
    // let root_key = get_root(&client, &token).await.unwrap();

    let (index, fs_map) = load_or_create_indexs().await;

    let file_id = fs_map.get(remarkable_path).unwrap();

    download_file(
        &client,
        &token,
        remarkable_path,
        destination_path,
        &index.get(file_id).unwrap().object_key,
    )
    .await;
}

/// Gets the metadata of a file
///
///     Use this on the hash of a file retrieved from the root listing not on a component of a file
///
/// # Arguments
/// * `client` - The HTTP client to use for the request
/// * `list_entry` - The list entry to get the metadata for
///
/// # Returns
/// * `Option<DocumentMetadata>` - The metadata on success, or None
pub async fn get_metadata(
    client: &Client,
    list_entry: &ListEntry,
    token: &str,
) -> Option<RawMetadata> {
    let file_entries = get_file_listing(client, &list_entry.object_key, token)
        .await
        .ok()?;

    let metadata_entry = file_entries
        .iter()
        .find(|entry| entry.id.ends_with(".metadata"));

    // TODO: Can probably rewrite this since all files have same prefix

    let object_key = list_entry.object_key.clone();
    let id = list_entry.id.clone();
    if let Some(metadata_entry) = metadata_entry {
        let metadata = get_file(client, &metadata_entry.object_key, token)
            .await
            .ok()?;
        let mut raw_metadata = metadata
            .json::<RawMetadata>()
            .await
            .or_else(|err| {
                dbg!(&err);
                Err(err)
            })
            .ok()?;
        raw_metadata.id = Some(id);
        raw_metadata.object_key = Some(object_key);
        Option::Some(raw_metadata)
    } else {
        None
    }
}

async fn build_index(
    client: &Client,
    root_key: ObjectKey,
    token: &str,
) -> HashMap<String, Metadata> {
    let root_listing = get_root_listing(client, root_key, token).await.unwrap();

    let mut raw_metadatas = Vec::new();
    for entry in root_listing {
        let metadata = get_metadata(&client, &entry, token).await;
        raw_metadatas.push(metadata);
    }

    let mut metadatas = Vec::new();
    for metadata in raw_metadatas {
        if let Some(metadata) = metadata {
            metadatas.push(Metadata::from(metadata));
        }
    }
    let mut index = HashMap::new();
    for metadata in metadatas {
        let key = &metadata.id;
        index.insert(key.to_string(), metadata);
    }

    index
}

async fn load_or_create_indexs() -> (HashMap<String, Metadata>, HashMap<String, String>) {
    let client = Client::new();
    let token = refresh_token(&client).await.unwrap();
    let root_key = Config::load().root_key;

    let index = fs::read_to_string("index.json").ok();
    let fs_map: Option<String> = fs::read_to_string("fs_map.json").ok();

    if index.is_none() || fs_map.is_none() {
        let index = build_index(&client, root_key, &token).await;

        let fs_map = build_fs_map(&index);

        fs::write("index.json", serde_json::to_string(&index).unwrap()).unwrap();
        fs::write("fs_map.json", serde_json::to_string(&fs_map).unwrap()).unwrap();

        (index, fs_map)
    } else {
        let fs_map = serde_json::from_str(&fs_map.unwrap()).unwrap();
        let index = serde_json::from_str(&index.unwrap()).unwrap();

        (index, fs_map)
    }
}

/// Builds a map of file paths to their names
///
/// # Arguments
/// * `index` - The index of the files
///
/// # Returns
/// * `HashMap<String, String>` - The map of file paths to their names
fn build_fs_map(index: &HashMap<String, Metadata>) -> HashMap<String, String> {
    let mut fs_map = HashMap::new();
    for (id, value) in index {
        if value.doc_type == "DocumentType" {
            fs_map.insert(build_file_path(index, &id), id.clone().to_string());
        }
    }
    fs_map
}

/// Builds the file path for a given id
///
///     Recursively builds the path by looking up the parent id
///
/// # Arguments
/// * `index` - The index of the files
/// * `id` - The id of the file we want to build the path for
///
/// # Returns
/// * `String` - The file path
fn build_file_path(index: &HashMap<String, Metadata>, id: &str) -> String {
    if id == "trash" {
        return "trash".to_string();
    }
    println!("{:?}", index.get(id).unwrap());

    if index.get(id).unwrap().parent == "" {
        return index.get(id).unwrap().visible_name.to_string();
    }

    return build_file_path(index, index.get(id).unwrap().parent.as_str())
        + "/"
        + index.get(id).unwrap().visible_name.as_str();
}

/// Pulls all files for your account from remarkable cloud and stores in file tree
///
/// # Arguments
/// * `target_path` - The path to pull the files to
pub async fn pull_all_files() {
    let client = Client::new();
    let _token = refresh_token(&client).await.unwrap();
    let target_path = Config::load().data_path;

    let (_index, fs_map) = load_or_create_indexs().await;

    let mut count = 0;
    for (key, value) in &fs_map {
        download_file(
            &client,
            &_token,
            key.as_str(),
            target_path.as_str(),
            &_index.get(value).unwrap().object_key,
        )
        .await;
        count += 1;
        println!("Downloaded file {}/{}: {}", count, fs_map.len(), key);
    }
}

/// Downloads a file from remarkable cloud and stores it in the destination path
///
/// TODO: propogate errors back up
///
/// # Arguments
/// * `client` - The HTTP client to use for the request
/// * `token` - The token to use for the request
/// * `remarkable_path` - The path of the file in remarkable cloud
/// * `destination_path` - The path to store the file
/// * `object_id` - The id of the file to download
async fn download_file(
    client: &Client,
    token: &str,
    remarkable_path: &str,
    destination_path: &str,
    object_id: &ObjectKey,
) {
    let list_entries = get_file_listing(&client, object_id, &token).await.unwrap();

    fs::create_dir_all(
        destination_path.to_string()
            + "/"
            + remarkable_path
            + "/"
            + list_entries[0].id.split('.').next().unwrap(),
    )
    .unwrap_or_else(|_| eprintln!("File already exists"));

    for list_entry in list_entries {
        let file = get_file(&client, &list_entry.object_key, &token)
            .await
            .unwrap();
        fs::write(
            destination_path.to_string() + "/" + remarkable_path + "/" + &list_entry.id,
            file.bytes().await.unwrap(),
        )
        .unwrap_or_else(|_| eprintln!("Error writing file, but continuing with other files"));
    }
}

// async fn download_changed_files(client: &Client, token: &str, target_path: &str) {
//     let (index, fs_map) = load_or_create_indexs().await;
//     let config = Config::load();

//     let new_index = build_index(&client, config.root_key, &token).await;
// }
