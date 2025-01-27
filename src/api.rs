use reqwest::{Client, Response};

use std::collections::HashMap;

use std::fs;

use crate::api::types::*;

// The domain for the reMarkable auth service
static AUTH_DOMAIN: &str = "https://webapp.cloud.remarkable.com";

// The domain for the reMarkable internal storage service
static INTERNAL_DOMAIN: &str = "https://internal.cloud.remarkable.com";

/// Gets a device token for the reMarkable auth service
///
///  And saves it to a file
///
/// # Arguments
/// * `client` - The HTTP client to use for the request
/// * `code` - The code to use for the request
///
/// # Returns
/// * `Result<String, reqwest::Error>` - The token on success, or an error
pub async fn get_token(client: &Client, code: &str) -> Result<String, reqwest::Error> {
    let mut map = HashMap::new();
    map.insert("code", code);
    map.insert("DeviceDesc", "desktop-windows");
    map.insert("DeviceID", "1234567890");

    let res = client
        .post(format!("{}/token/json/2/device/new", AUTH_DOMAIN))
        .json(&map)
        .send()
        .await?;

    let token = res.text().await?;

    // println!("Token: {}", token);

    Ok(token)
}

/// Refreshes a user token for the reMarkable auth service
///
///     Returns a new token for the user to use in the internal storage service
///
/// # Arguments
/// * `client` - The HTTP client to use for the request
///
/// # Returns
/// * `Result<String, reqwest::Error>` - The token on success, or an error
pub async fn refresh_token(client: &Client) -> Result<String, reqwest::Error> {
    let token = Config::load().device_token;

    let res = client
        .post(format!("{}/token/json/2/user/new", AUTH_DOMAIN))
        .header("Authorization", format!("Bearer {}", token))
        .header("Content-Length", "0")
        .send()
        .await?;

    let token = res.text().await?;

    Ok(token)
}

/// Gets the service host for the reMarkable internal storage service
///
///     Used by API v2, probably can delete
///
/// # Arguments
/// * `client` - The HTTP client to use for the request
/// * `token` - The token to use for the request
///
/// # Returns
/// * `Result<String, reqwest::Error>` - The service host on success, or an error
pub async fn service_discovery(client: &Client, token: &str) -> Result<String, reqwest::Error> {
    let res = client
        .get("https://service-manager-production-dot-remarkable-production.appspot.com/service/json/1/document-storage?environment=production&group=auth0%7C5a68dc51cb30df3877a1d7c4&apiVer=2")
        .header("Authorization", format!("Bearer {}", token))
            .send()
            .await?;

    let service_info: ServiceResponse = res.json::<ServiceResponse>().await?;

    Ok(service_info.host)
}

/// Gets the root hash from the the internal storage service
///
///     This is used to access the file list
///
/// # Arguments
/// * `client` - The HTTP client to use for the request
/// * `token` - The token to use for the request
///
/// # Returns
/// * `Result<String, reqwest::Error>` - The root hash on success, or an error
pub async fn get_root(client: &Client, token: &str) -> Result<String, reqwest::Error> {
    let res = client
        .get(format!("{}/sync/v3/root", INTERNAL_DOMAIN))
        .header("Authorization", format!("Bearer {}", token))
        .send()
        .await?;

    let root_response: RootResponse = res.json::<RootResponse>().await?;

    Ok(root_response.object_key)
}

/// Gets all files in the root directory
///
///     The root listing contains a list of all the files, not just ones in the root directory.
///     This is due to the fact that Remarkable uses a flat file system.
///
/// # Arguments
/// * `client` - The HTTP client to use for the request
///
/// # Returns
/// * `Result<String, reqwest::Error>` - The root hash string on success, or an error
pub async fn get_root_listing(
    client: &Client,
    object_key: ObjectKey,
    token: &str,
) -> Result<Vec<ListEntry>, reqwest::Error> {
    let res = client
        .get(format!("{}/sync/v3/files/{}", INTERNAL_DOMAIN, object_key))
        .header("Authorization", format!("Bearer {}", token))
        .send()
        .await?;

    let text = String::from(res.text().await?);
    let list_lines = text.split("\n").collect::<Vec<&str>>();

    let list_entries: Vec<Option<ListEntry>> = list_lines
        .iter()
        .map(|entry| {
            let parts = entry.split(":").collect::<Vec<&str>>();

            if parts.len() < 5 {
                return None;
            }

            Some(ListEntry {
                object_key: parts[0].to_string(),
                // blob_type: parts[1].to_string(),
                id: parts[2].to_string(),
                // file_count: parts[3].parse::<i32>().unwrap(),
                // size: parts[4].parse::<i64>().unwrap(),
            })
        })
        .collect();

    Ok(list_entries.into_iter().filter_map(|x| x).collect())
}

/// Gets the file listing for a given list entry
///
///     A file listing consists of components of a file, such as pages or metadata
///
/// # Arguments
/// * `client` - The HTTP client to use for the request
/// * `list_entry` - The list entry to get the file listing for
///
/// # Returns
/// * `Result<Vec<ListEntry>, reqwest::Error>` - The file listing on success, or an error
pub async fn get_file_listing(
    client: &Client,
    object_key: &ObjectKey,
    token: &str,
) -> Result<Vec<ListEntry>, reqwest::Error> {
    let res = get_file(client, object_key, token).await?;

    let text = String::from(res.text().await?);
    let list_lines = text.split("\n").collect::<Vec<&str>>();

    let list_entries: Vec<Option<ListEntry>> = list_lines
        .iter()
        .map(|entry| {
            let parts = entry.split(":").collect::<Vec<&str>>();

            // Skip lines that aren't valid entry
            if parts.len() < 5 {
                // dbg!(&parts);
                return None;
            }

            Some(ListEntry {
                object_key: parts[0].to_string(),
                // blob_type: parts[1].to_string(),
                id: parts[2].to_string(),
                // file_count: parts[3].parse::<i32>().unwrap(),
                // size: parts[4].parse::<i64>().unwrap(),
            })
        })
        .collect();

    Ok(list_entries.into_iter().filter_map(|x| x).collect())
}

/// Gets a generic file from the internal storage service
///
/// # Arguments
/// * `client` - The HTTP client to use for the request
/// * `list_entry` - The list entry to get the file for
///
/// # Returns
/// * `Result<Response, reqwest::Error>` - The file on success, or an error
pub async fn get_file(
    client: &Client,
    object_key: &ObjectKey,
    token: &str,
) -> Result<Response, reqwest::Error> {
    let res = client
        .get(format!("{}/sync/v3/files/{}", INTERNAL_DOMAIN, object_key))
        .header("Authorization", format!("Bearer {}", token))
        .send()
        .await?;

    Ok(res)
}

pub async fn put_new_file(
    client: &Client,
    object_key: ObjectKey,
    path: &str,
    token: &str,
) -> Result<Response, reqwest::Error> {
    // TODO: Get x-goog-hash for file
    let hash = "crc32c=kziBcg==";
    // TODO: Get content-length for file
    let content_length = fs::metadata(path).unwrap().len();
    // TODO: Serialize file to

    let res = client
        .put(format!("{}/sync/v3/files/{}", INTERNAL_DOMAIN, object_key))
        .header("Authorization", format!("Bearer {}", token))
        .header("Rm-Filename", "placeholder")
        .header("Content-Length", content_length.to_string())
        .header("X-Goog-Hash", hash)
        .send()
        .await?;

    Ok(res)
}

pub mod types {
    use chrono;
    use serde::{Deserialize, Serialize};
    use std::fs;
    pub type ObjectKey = String;

    #[derive(Debug, Serialize, Deserialize)]
    pub struct ServiceResponse {
        #[serde(rename = "Status")]
        pub status: String,
        #[serde(rename = "Host")]
        pub host: String,
    }

    #[derive(Debug, Serialize, Deserialize)]
    pub struct RootResponse {
        #[serde(rename = "hash")]
        pub object_key: ObjectKey,
        pub generation: i64,
        #[serde(rename = "schemaVersion")]
        pub schema_version: i32,
    }

    // Represents the metadata of a file
    #[derive(Debug, Serialize, Deserialize)]
    pub struct RawMetadata {
        pub object_key: Option<ObjectKey>,
        pub id: Option<String>,
        #[serde(rename = "lastModified")]
        pub last_modified: String,
        #[serde(rename = "lastOpened")]
        pub last_opened: Option<String>,
        #[serde(rename = "lastOpenedPage")]
        pub last_opened_page: Option<i32>,
        pub parent: ObjectKey,
        pub pinned: bool,
        #[serde(rename = "type")]
        pub doc_type: String,
        #[serde(rename = "visibleName")]
        pub visible_name: String,
    }

    #[derive(Debug, Serialize, Deserialize)]

    pub struct Metadata {
        pub id: String,
        pub object_key: ObjectKey,
        pub last_modified: String,
        pub last_opened: String,
        pub last_opened_page: i32,
        pub parent: ObjectKey,
        pub pinned: bool,
        pub doc_type: String,
        pub visible_name: String,
    }

    impl From<RawMetadata> for Metadata {
        fn from(metadata: RawMetadata) -> Self {
            Self {
                object_key: metadata.object_key.unwrap_or("".to_string()),
                id: metadata.id.unwrap_or("".to_string()),
                last_modified: metadata.last_modified,
                last_opened: metadata.last_opened.unwrap_or("".to_string()),
                last_opened_page: metadata.last_opened_page.unwrap_or(-1),
                parent: metadata.parent,
                pinned: metadata.pinned,
                doc_type: metadata.doc_type,
                visible_name: metadata.visible_name,
            }
        }
    }

    // Represents a file in the root listing or a component of a file in the file listing
    #[derive(Debug, Serialize, Deserialize)]
    pub struct ListEntry {
        pub object_key: ObjectKey,
        // blob_type: String,
        pub id: String,
        // file_count: i32,
        // size: i64,
    }

    // Represents the configuration of the sync
    #[derive(Debug, Serialize, Deserialize)]
    pub struct Config {
        pub device_token: String,
        pub root_key: ObjectKey,
        pub data_path: String,
        pub last_update_ts: i64,
    }

    impl Config {
        pub fn new(device_token: String, root_key: ObjectKey, data_path: String) -> Self {
            Self {
                device_token,
                root_key,
                data_path,
                last_update_ts: 0,
            }
        }

        pub fn load() -> Self {
            let config = fs::read_to_string("config.json").unwrap();
            serde_json::from_str(&config).unwrap()
        }

        pub fn save(&self) {
            fs::write("config.json", serde_json::to_string(self).unwrap()).unwrap();
        }
    }
}
