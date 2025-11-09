use reqwest::Client;
use serde_json;

use crate::api::types::*;
use crate::api::*;

use std::collections::HashMap;

use std::fs;
use lopdf::Document;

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

/// Counts the number of pages in a PDF file
///
/// # Arguments
/// * `pdf_path` - Path to the PDF file
///
/// # Returns
/// * `Result<i32, String>` - Number of pages or error
fn count_pdf_pages(pdf_path: &str) -> Result<i32, String> {
    let doc = Document::load(pdf_path)
        .map_err(|e| format!("Failed to load PDF: {}", e))?;
    Ok(doc.get_pages().len() as i32)
}

/// Pushes a PDF file to remarkable cloud in a specific folder
///
/// # Arguments
/// * `pdf_path` - Path to the local PDF file
/// * `visible_name` - Name to display in remarkable cloud (without .pdf extension)
/// * `folder_path` - Path to the folder (e.g., "My Folder/Subfolder" or "" for root)
pub async fn push_pdf(pdf_path: &str, visible_name: &str, folder_path: &str) {
    let client = Client::new();
    let token = refresh_token(&client).await.unwrap();

    // Load index to find parent folder
    let (index, _fs_map) = load_or_create_indexs().await;

    // Find parent folder ID
    let parent_id = if folder_path.is_empty() {
        "".to_string() // Root folder
    } else {
        // Find folder by path
        let folder_id = index
            .iter()
            .find(|(_, metadata)| {
                metadata.doc_type == "CollectionType"
                    && build_file_path(&index, metadata.id.as_str()) == folder_path
            })
            .map(|(id, _)| id.clone());

        match folder_id {
            Some(id) => id,
            None => {
                eprintln!("Folder '{}' not found. Using root folder.", folder_path);
                "".to_string()
            }
        }
    };

    println!("Reading PDF file...");
    let pdf_data = fs::read(pdf_path).expect("Failed to read PDF file");

    let page_count = count_pdf_pages(pdf_path)
        .expect("Failed to count PDF pages");

    println!("PDF has {} pages", page_count);

    // Generate UUID for the file
    let file_id = generate_uuid();

    println!("Creating file components...");

    // Create metadata
    let metadata = RawMetadata::new_for_upload(visible_name.to_string(), parent_id);
    let metadata_json = serde_json::to_vec(&metadata).unwrap();

    // Create content file
    let content = ContentFile::new_for_pdf(page_count);
    let content_json = serde_json::to_vec(&content).unwrap();

    // Create pagedata (empty for PDFs)
    let pagedata = b"";

    println!("Uploading file components...");

    // Upload all components
    let metadata_hash = put_file_component(
        &client,
        &metadata_json,
        &format!("{}.metadata", file_id),
        &token,
    )
    .await
    .expect("Failed to upload metadata");

    let content_hash = put_file_component(
        &client,
        &content_json,
        &format!("{}.content", file_id),
        &token,
    )
    .await
    .expect("Failed to upload content");

    let pdf_hash = put_file_component(
        &client,
        &pdf_data,
        &format!("{}.pdf", file_id),
        &token,
    )
    .await
    .expect("Failed to upload PDF");

    let pagedata_hash = put_file_component(
        &client,
        pagedata,
        &format!("{}.pagedata", file_id),
        &token,
    )
    .await
    .expect("Failed to upload pagedata");

    println!("Creating file listing...");

    // Create file listing (list of all components)
    let file_listing = format!(
        "3\n{}:0:{}.content:0:{}\n{}:0:{}.metadata:0:{}\n{}:0:{}.pagedata:0:{}\n{}:0:{}.pdf:0:{}",
        content_hash, file_id, content_json.len(),
        metadata_hash, file_id, metadata_json.len(),
        pagedata_hash, file_id, pagedata.len(),
        pdf_hash, file_id, pdf_data.len()
    );

    // Upload file listing
    let file_listing_hash = put_file_component(
        &client,
        file_listing.as_bytes(),
        &format!("{}.file", file_id),
        &token,
    )
    .await
    .expect("Failed to upload file listing");

    println!("Updating root listing...");

    // Get current root and its listing
    let config = Config::load();
    let root_response = get_file(&client, &config.root_key, &token)
        .await
        .expect("Failed to get root listing");
    let current_root_listing = root_response.text().await.unwrap();

    // Calculate total size
    let total_size = metadata_json.len() + content_json.len() + pagedata.len() + pdf_data.len();

    // Update root listing
    let new_root_hash = update_root_listing(
        &client,
        &current_root_listing,
        &file_listing_hash,
        &file_id,
        4, // 4 components: metadata, content, pagedata, pdf
        total_size,
        &token,
    )
    .await
    .expect("Failed to update root listing");

    println!("Updating root reference...");

    // Get current generation number
    let _root_info = get_root(&client, &token).await.unwrap();
    // For now, use a simple incrementing generation
    let generation = chrono::Utc::now().timestamp_millis();

    // Update root reference
    update_root_reference(&client, &new_root_hash, generation, &token)
        .await
        .expect("Failed to update root reference");

    // Update local config with new root key
    let mut config = Config::load();
    config.root_key = new_root_hash.clone();
    config.save();

    // Invalidate cache
    let _ = fs::remove_file("index.json");
    let _ = fs::remove_file("fs_map.json");

    println!("Successfully uploaded '{}' to remarkable cloud!", visible_name);
}

/// Replaces an existing PDF file with a new one
///
/// # Arguments
/// * `remarkable_path` - Path to the file in remarkable cloud (e.g., "Folder/Document Name")
/// * `new_pdf_path` - Path to the new local PDF file
pub async fn replace_pdf(remarkable_path: &str, new_pdf_path: &str) {
    let client = Client::new();
    let token = refresh_token(&client).await.unwrap();

    // Load index to find the file
    let (index, fs_map) = load_or_create_indexs().await;

    let file_id = fs_map
        .get(remarkable_path)
        .expect(&format!("File '{}' not found in remarkable cloud", remarkable_path));

    let file_metadata = index
        .get(file_id)
        .expect("File metadata not found");

    println!("Found file: {}", file_metadata.visible_name);
    println!("Reading new PDF file...");

    let pdf_data = fs::read(new_pdf_path).expect("Failed to read PDF file");
    let page_count = count_pdf_pages(new_pdf_path)
        .expect("Failed to count PDF pages");

    println!("New PDF has {} pages", page_count);

    // Create updated metadata (keep same visible name and parent)
    let metadata = RawMetadata::new_for_upload(
        file_metadata.visible_name.clone(),
        file_metadata.parent.clone(),
    );
    let metadata_json = serde_json::to_vec(&metadata).unwrap();

    // Create content file
    let content = ContentFile::new_for_pdf(page_count);
    let content_json = serde_json::to_vec(&content).unwrap();

    // Create pagedata
    let pagedata = b"";

    println!("Uploading new file components...");

    // Upload all components with same file_id
    let metadata_hash = put_file_component(
        &client,
        &metadata_json,
        &format!("{}.metadata", file_id),
        &token,
    )
    .await
    .expect("Failed to upload metadata");

    let content_hash = put_file_component(
        &client,
        &content_json,
        &format!("{}.content", file_id),
        &token,
    )
    .await
    .expect("Failed to upload content");

    let pdf_hash = put_file_component(
        &client,
        &pdf_data,
        &format!("{}.pdf", file_id),
        &token,
    )
    .await
    .expect("Failed to upload PDF");

    let pagedata_hash = put_file_component(
        &client,
        pagedata,
        &format!("{}.pagedata", file_id),
        &token,
    )
    .await
    .expect("Failed to upload pagedata");

    println!("Creating new file listing...");

    // Create file listing
    let file_listing = format!(
        "3\n{}:0:{}.content:0:{}\n{}:0:{}.metadata:0:{}\n{}:0:{}.pagedata:0:{}\n{}:0:{}.pdf:0:{}",
        content_hash, file_id, content_json.len(),
        metadata_hash, file_id, metadata_json.len(),
        pagedata_hash, file_id, pagedata.len(),
        pdf_hash, file_id, pdf_data.len()
    );

    // Upload new file listing
    let new_file_listing_hash = put_file_component(
        &client,
        file_listing.as_bytes(),
        &format!("{}.file", file_id),
        &token,
    )
    .await
    .expect("Failed to upload file listing");

    println!("Updating root listing...");

    // Get current root and its listing
    let config = Config::load();
    let root_response = get_file(&client, &config.root_key, &token)
        .await
        .expect("Failed to get root listing");
    let current_root_listing = root_response.text().await.unwrap();

    // Remove old entry and add new one
    let lines: Vec<&str> = current_root_listing.lines().collect();
    let mut new_lines = vec![lines[0]]; // Keep schema version

    // Calculate total size
    let total_size = metadata_json.len() + content_json.len() + pagedata.len() + pdf_data.len();

    // Add all entries except the old one, then add the new one
    for line in lines.iter().skip(1) {
        if !line.contains(&file_id.to_string()) {
            new_lines.push(line);
        }
    }

    // Add new entry
    let new_entry = format!(
        "{}:80000000:{}:4:{}",
        new_file_listing_hash, file_id, total_size
    );
    new_lines.push(&new_entry);

    let new_listing = new_lines.join("\n");

    // Upload new root listing
    let new_root_hash = put_file_component(
        &client,
        new_listing.as_bytes(),
        "root.docSchema",
        &token,
    )
    .await
    .expect("Failed to upload new root listing");

    println!("Updating root reference...");

    // Update root reference
    let generation = chrono::Utc::now().timestamp_millis();
    update_root_reference(&client, &new_root_hash, generation, &token)
        .await
        .expect("Failed to update root reference");

    // Update local config
    let mut config = Config::load();
    config.root_key = new_root_hash.clone();
    config.save();

    // Invalidate cache
    let _ = fs::remove_file("index.json");
    let _ = fs::remove_file("fs_map.json");

    println!("Successfully replaced '{}' with new PDF!", remarkable_path);
}

// async fn download_changed_files(client: &Client, token: &str, target_path: &str) {
//     let (index, fs_map) = load_or_create_indexs().await;
//     let config = Config::load();

//     let new_index = build_index(&client, config.root_key, &token).await;
// }
