use reqwest::{Client, Response};

use std::collections::HashMap;

use crate::api::types::*;

use sha2::{Digest, Sha256};
use uuid::Uuid;
use base64::Engine;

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

/// Calculates the SHA256 hash of data
///
/// # Arguments
/// * `data` - The data to hash
///
/// # Returns
/// * `String` - The hex-encoded SHA256 hash
pub fn calculate_hash(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    let result = hasher.finalize();
    hex::encode(result)
}

/// Calculates the CRC32C hash in Google Cloud Storage format
///
/// # Arguments
/// * `data` - The data to hash
///
/// # Returns
/// * `String` - The base64-encoded CRC32C hash in format "crc32c=..."
pub fn calculate_crc32c(data: &[u8]) -> String {
    let checksum = crc32c::crc32c(data);
    format!("crc32c={}", base64::prelude::BASE64_STANDARD.encode(checksum.to_be_bytes()))
}

/// Generates a new UUID v4
///
/// # Returns
/// * `String` - A new UUID in string format
pub fn generate_uuid() -> String {
    Uuid::new_v4().to_string()
}

/// Gets the current timestamp in ISO 8601 format (remarkable format)
///
/// # Returns
/// * `String` - Current timestamp in format used by remarkable
pub fn get_timestamp() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

/// Uploads a single file component to remarkable cloud
///
/// # Arguments
/// * `client` - The HTTP client to use for the request
/// * `data` - The file data to upload
/// * `filename` - The filename to use (e.g., "{uuid}.metadata")
/// * `token` - The authentication token
///
/// # Returns
/// * `Result<String, reqwest::Error>` - The object key (hash) on success, or an error
pub async fn put_file_component(
    client: &Client,
    data: &[u8],
    filename: &str,
    token: &str,
) -> Result<String, reqwest::Error> {
    let object_key = calculate_hash(data);
    let crc32c_hash = calculate_crc32c(data);

    let res = client
        .put(format!("{}/sync/v3/files/{}", INTERNAL_DOMAIN, object_key))
        .header("Authorization", format!("Bearer {}", token))
        .header("Rm-Filename", filename)
        .header("Content-Length", data.len().to_string())
        .header("X-Goog-Hash", crc32c_hash)
        .body(data.to_vec())
        .send()
        .await?;

    if res.status().is_success() {
        Ok(object_key)
    } else {
        // Return error for non-success status
        Err(res.error_for_status().unwrap_err())
    }
}

/// Updates the root listing with a new file entry
///
/// # Arguments
/// * `client` - The HTTP client to use
/// * `current_root_listing` - Current root listing content
/// * `new_file_hash` - Hash of the new file to add
/// * `new_file_id` - ID of the new file
/// * `file_component_count` - Number of components in the file
/// * `total_size` - Total size of all file components
/// * `token` - Authentication token
///
/// # Returns
/// * `Result<String, reqwest::Error>` - New root listing hash on success
pub async fn update_root_listing(
    client: &Client,
    current_root_listing: &str,
    new_file_hash: &str,
    new_file_id: &str,
    file_component_count: usize,
    total_size: usize,
    token: &str,
) -> Result<String, reqwest::Error> {
    // Format: hash:80000000:id:fileCount:size
    let new_entry = format!(
        "{}:80000000:{}:{}:{}",
        new_file_hash, new_file_id, file_component_count, total_size
    );

    let mut lines: Vec<&str> = current_root_listing.lines().collect();

    // First line is schema version (3), keep it
    if lines.is_empty() {
        lines.push("3");
    }

    // Add new file entry
    let new_listing = if lines.len() == 1 {
        format!("{}\n{}", lines[0], new_entry)
    } else {
        format!("{}\n{}", current_root_listing.trim(), new_entry)
    };

    // Upload new root listing
    let new_listing_bytes = new_listing.as_bytes();
    let new_root_hash = put_file_component(
        client,
        new_listing_bytes,
        "root.docSchema",
        token
    ).await?;

    Ok(new_root_hash)
}

/// Updates the root reference to point to a new root listing
///
/// # Arguments
/// * `client` - The HTTP client
/// * `new_root_hash` - The new root listing hash
/// * `token` - Authentication token
///
/// # Returns
/// * `Result<(), reqwest::Error>` - Success or error
pub async fn update_root_reference(
    client: &Client,
    new_root_hash: &str,
    generation: i64,
    token: &str,
) -> Result<(), reqwest::Error> {
    let root_data = serde_json::json!({
        "hash": new_root_hash,
        "generation": generation + 1,
        "schemaVersion": 3
    });

    let root_bytes = serde_json::to_vec(&root_data).unwrap();
    let crc32c_hash = calculate_crc32c(&root_bytes);

    let _res = client
        .put(format!("{}/sync/v3/root", INTERNAL_DOMAIN))
        .header("Authorization", format!("Bearer {}", token))
        .header("Rm-Filename", "roothash")
        .header("Content-Length", root_bytes.len().to_string())
        .header("X-Goog-Hash", crc32c_hash)
        .body(root_bytes)
        .send()
        .await?;

    Ok(())
}

pub mod types {
    use serde::{Deserialize, Serialize};
    use std::fs;
    pub type ObjectKey = String;

    // Content file structure for PDF uploads
    #[derive(Debug, Serialize, Deserialize)]
    pub struct ContentFile {
        #[serde(rename = "dummyDocument")]
        pub dummy_document: bool,
        #[serde(rename = "extraMetadata")]
        pub extra_metadata: ExtraMetadata,
        #[serde(rename = "fileType")]
        pub file_type: String,
        #[serde(rename = "fontName")]
        pub font_name: String,
        #[serde(rename = "lastOpenedPage")]
        pub last_opened_page: i32,
        #[serde(rename = "lineHeight")]
        pub line_height: i32,
        pub margins: i32,
        #[serde(rename = "pageCount")]
        pub page_count: i32,
        pub pages: Vec<String>,
        pub orientation: String,
        #[serde(rename = "originalPageCount")]
        pub original_page_count: i32,
        #[serde(rename = "pageTags")]
        pub page_tags: Vec<PageTag>,
        #[serde(rename = "textAlignment")]
        pub text_alignment: String,
        #[serde(rename = "textScale")]
        pub text_scale: i32,
        pub transform: Transform,
    }

    #[derive(Debug, Serialize, Deserialize)]
    pub struct ExtraMetadata {
        #[serde(rename = "LastBallpointColor")]
        pub last_ballpoint_color: String,
        #[serde(rename = "LastBallpointSize")]
        pub last_ballpoint_size: String,
        #[serde(rename = "LastBallpointv2Color")]
        pub last_ballpoint_v2_color: String,
        #[serde(rename = "LastBallpointv2Size")]
        pub last_ballpoint_v2_size: String,
        #[serde(rename = "LastEraseSectionColor")]
        pub last_erase_section_color: String,
        #[serde(rename = "LastEraseSectionSize")]
        pub last_erase_section_size: String,
        #[serde(rename = "LastEraserColor")]
        pub last_eraser_color: String,
        #[serde(rename = "LastEraserSize")]
        pub last_eraser_size: String,
        #[serde(rename = "LastEraserTool")]
        pub last_eraser_tool: String,
        #[serde(rename = "LastFinelinerColor")]
        pub last_fineliner_color: String,
        #[serde(rename = "LastFinelinerSize")]
        pub last_fineliner_size: String,
        #[serde(rename = "LastFinelinerv2Color")]
        pub last_fineliner_v2_color: String,
        #[serde(rename = "LastFinelinerv2Size")]
        pub last_fineliner_v2_size: String,
        #[serde(rename = "LastHighlighterColor")]
        pub last_highlighter_color: String,
        #[serde(rename = "LastHighlighterSize")]
        pub last_highlighter_size: String,
        #[serde(rename = "LastHighlighterv2Color")]
        pub last_highlighter_v2_color: String,
        #[serde(rename = "LastHighlighterv2Size")]
        pub last_highlighter_v2_size: String,
        #[serde(rename = "LastMarkerColor")]
        pub last_marker_color: String,
        #[serde(rename = "LastMarkerSize")]
        pub last_marker_size: String,
        #[serde(rename = "LastMarkerv2Color")]
        pub last_marker_v2_color: String,
        #[serde(rename = "LastMarkerv2Size")]
        pub last_marker_v2_size: String,
        #[serde(rename = "LastPen")]
        pub last_pen: String,
        #[serde(rename = "LastPencilColor")]
        pub last_pencil_color: String,
        #[serde(rename = "LastPencilSize")]
        pub last_pencil_size: String,
        #[serde(rename = "LastPencilv2Color")]
        pub last_pencil_v2_color: String,
        #[serde(rename = "LastPencilv2Size")]
        pub last_pencil_v2_size: String,
        #[serde(rename = "LastReservedPenColor")]
        pub last_reserved_pen_color: String,
        #[serde(rename = "LastReservedPenSize")]
        pub last_reserved_pen_size: String,
        #[serde(rename = "LastSelectionToolColor")]
        pub last_selection_tool_color: String,
        #[serde(rename = "LastSelectionToolSize")]
        pub last_selection_tool_size: String,
        #[serde(rename = "LastSharpPencilColor")]
        pub last_sharp_pencil_color: String,
        #[serde(rename = "LastSharpPencilSize")]
        pub last_sharp_pencil_size: String,
        #[serde(rename = "LastSharpPencilv2Color")]
        pub last_sharp_pencil_v2_color: String,
        #[serde(rename = "LastSharpPencilv2Size")]
        pub last_sharp_pencil_v2_size: String,
        #[serde(rename = "LastSolidPenColor")]
        pub last_solid_pen_color: String,
        #[serde(rename = "LastSolidPenSize")]
        pub last_solid_pen_size: String,
        #[serde(rename = "LastTool")]
        pub last_tool: String,
        #[serde(rename = "LastZoomToolColor")]
        pub last_zoom_tool_color: String,
        #[serde(rename = "LastZoomToolSize")]
        pub last_zoom_tool_size: String,
    }

    #[derive(Debug, Serialize, Deserialize)]
    pub struct PageTag {
        pub name: String,
        pub timestamp: i64,
    }

    #[derive(Debug, Serialize, Deserialize)]
    pub struct Transform {
        pub m11: i32,
        pub m12: i32,
        pub m13: i32,
        pub m21: i32,
        pub m22: i32,
        pub m23: i32,
        pub m31: i32,
        pub m32: i32,
        pub m33: i32,
    }

    impl Default for ExtraMetadata {
        fn default() -> Self {
            Self {
                last_ballpoint_color: "Black".to_string(),
                last_ballpoint_size: "2".to_string(),
                last_ballpoint_v2_color: "Black".to_string(),
                last_ballpoint_v2_size: "2".to_string(),
                last_erase_section_color: "Black".to_string(),
                last_erase_section_size: "2".to_string(),
                last_eraser_color: "Black".to_string(),
                last_eraser_size: "2".to_string(),
                last_eraser_tool: "Eraser".to_string(),
                last_fineliner_color: "Black".to_string(),
                last_fineliner_size: "2".to_string(),
                last_fineliner_v2_color: "Black".to_string(),
                last_fineliner_v2_size: "2".to_string(),
                last_highlighter_color: "Yellow".to_string(),
                last_highlighter_size: "2".to_string(),
                last_highlighter_v2_color: "Yellow".to_string(),
                last_highlighter_v2_size: "2".to_string(),
                last_marker_color: "Black".to_string(),
                last_marker_size: "2".to_string(),
                last_marker_v2_color: "Black".to_string(),
                last_marker_v2_size: "2".to_string(),
                last_pen: "Ballpointv2".to_string(),
                last_pencil_color: "Black".to_string(),
                last_pencil_size: "2".to_string(),
                last_pencil_v2_color: "Black".to_string(),
                last_pencil_v2_size: "2".to_string(),
                last_reserved_pen_color: "Black".to_string(),
                last_reserved_pen_size: "2".to_string(),
                last_selection_tool_color: "Black".to_string(),
                last_selection_tool_size: "2".to_string(),
                last_sharp_pencil_color: "Black".to_string(),
                last_sharp_pencil_size: "2".to_string(),
                last_sharp_pencil_v2_color: "Black".to_string(),
                last_sharp_pencil_v2_size: "2".to_string(),
                last_solid_pen_color: "Black".to_string(),
                last_solid_pen_size: "2".to_string(),
                last_tool: "Ballpointv2".to_string(),
                last_zoom_tool_color: "Black".to_string(),
                last_zoom_tool_size: "2".to_string(),
            }
        }
    }

    impl Default for Transform {
        fn default() -> Self {
            Self {
                m11: 1,
                m12: 0,
                m13: 0,
                m21: 0,
                m22: 1,
                m23: 0,
                m31: 0,
                m32: 0,
                m33: 1,
            }
        }
    }

    impl ContentFile {
        /// Creates a new ContentFile for a PDF with the given number of pages
        pub fn new_for_pdf(page_count: i32) -> Self {
            let pages: Vec<String> = (0..page_count).map(|_| String::new()).collect();

            Self {
                dummy_document: false,
                extra_metadata: ExtraMetadata::default(),
                file_type: "pdf".to_string(),
                font_name: String::new(),
                last_opened_page: 0,
                line_height: -1,
                margins: 100,
                page_count,
                pages,
                orientation: "portrait".to_string(),
                original_page_count: page_count,
                page_tags: vec![],
                text_alignment: "left".to_string(),
                text_scale: 1,
                transform: Transform::default(),
            }
        }
    }

    impl RawMetadata {
        /// Creates new metadata for uploading a PDF file
        pub fn new_for_upload(visible_name: String, parent: ObjectKey) -> Self {
            Self {
                object_key: None,
                id: None,
                last_modified: crate::api::get_timestamp(),
                last_opened: None,
                last_opened_page: None,
                parent,
                pinned: false,
                doc_type: "DocumentType".to_string(),
                visible_name,
            }
        }
    }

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_calculate_hash() {
        let data = b"Hello, World!";
        let hash = calculate_hash(data);

        // SHA256 hash of "Hello, World!"
        assert_eq!(hash, "dffd6021bb2bd5b0af676290809ec3a53191dd81c7f70a4b28688a362182986f");
    }

    #[test]
    fn test_calculate_hash_empty() {
        let data = b"";
        let hash = calculate_hash(data);

        // SHA256 hash of empty string
        assert_eq!(hash, "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
    }

    #[test]
    fn test_calculate_crc32c() {
        let data = b"Hello, World!";
        let crc = calculate_crc32c(data);

        // Should start with "crc32c="
        assert!(crc.starts_with("crc32c="));

        // Should be base64 encoded
        assert!(crc.len() > 7);
    }

    #[test]
    fn test_generate_uuid() {
        let uuid1 = generate_uuid();
        let uuid2 = generate_uuid();

        // UUIDs should be different
        assert_ne!(uuid1, uuid2);

        // UUID format should be valid (8-4-4-4-12)
        assert_eq!(uuid1.len(), 36);
        assert_eq!(uuid1.chars().filter(|c| *c == '-').count(), 4);
    }

    #[test]
    fn test_get_timestamp() {
        let ts = get_timestamp();

        // Should be a valid RFC3339 timestamp
        assert!(ts.contains("T"));
        assert!(ts.contains("Z"));
        assert!(ts.contains("-"));
    }

    #[test]
    fn test_content_file_creation() {
        let content = ContentFile::new_for_pdf(5);

        assert_eq!(content.page_count, 5);
        assert_eq!(content.original_page_count, 5);
        assert_eq!(content.pages.len(), 5);
        assert_eq!(content.file_type, "pdf");
        assert!(!content.dummy_document);
    }

    #[test]
    fn test_raw_metadata_creation() {
        let metadata = RawMetadata::new_for_upload(
            "Test Document".to_string(),
            "parent-id-123".to_string(),
        );

        assert_eq!(metadata.visible_name, "Test Document");
        assert_eq!(metadata.parent, "parent-id-123");
        assert_eq!(metadata.doc_type, "DocumentType");
        assert!(!metadata.pinned);
        assert!(metadata.last_modified.len() > 0);
    }

    #[test]
    fn test_extra_metadata_default() {
        let extra = ExtraMetadata::default();

        assert_eq!(extra.last_pen, "Ballpointv2");
        assert_eq!(extra.last_tool, "Ballpointv2");
        assert_eq!(extra.last_ballpoint_color, "Black");
    }

    #[test]
    fn test_transform_default() {
        let transform = Transform::default();

        // Identity matrix
        assert_eq!(transform.m11, 1);
        assert_eq!(transform.m22, 1);
        assert_eq!(transform.m33, 1);
        assert_eq!(transform.m12, 0);
        assert_eq!(transform.m21, 0);
    }
}
