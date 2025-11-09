# Remarkable Sync

A Rust-based CLI tool to sync files between the Remarkable Cloud and a local directory, with support for uploading and replacing PDFs.

This project is both a learning exercise in Rust and a practical tool for managing Remarkable Cloud files from the command line.

## Features

- **Setup & Authentication**: Connect to your Remarkable Cloud account using a one-time code
- **Download Files**: Pull all files or specific files from Remarkable Cloud
- **Upload PDFs**: Push PDF files to Remarkable Cloud, optionally to specific folders
- **Replace PDFs**: Update existing PDFs in Remarkable Cloud with new versions
- **Folder Support**: Organize PDFs into folders on your Remarkable device

## Installation

```bash
# Clone the repository
git clone <repository-url>
cd remarkable-sync

# Build the project
cargo build --release

# The binary will be available at target/release/remarkable-sync
```

## Usage

### Initial Setup

First, get a one-time code from Remarkable Cloud:
1. Visit https://my.remarkable.com/device/desktop/connect
2. Copy the one-time code

Then configure the tool:

```bash
# Setup without downloading files
remarkable-sync setup <code>

# Setup and immediately download all files
remarkable-sync setup <code> --pull <destination_path>
```

### Download Files

```bash
# Download all files from Remarkable Cloud
remarkable-sync sync

# Download a specific file
remarkable-sync get <remarkable_path> <destination_path>

# Example:
remarkable-sync get "My Folder/Document Name" ./downloads
```

### Upload PDF to Remarkable Cloud

```bash
# Upload PDF to root folder
remarkable-sync push <pdf_path> <name>

# Upload PDF to a specific folder
remarkable-sync push <pdf_path> <name> <folder_path>

# Examples:
remarkable-sync push document.pdf "My Document"
remarkable-sync push paper.pdf "Research Paper" "Work/Papers"
```

The `<folder_path>` should match the folder structure as it appears in Remarkable Cloud (e.g., "Parent Folder/Subfolder").

### Replace Existing PDF

```bash
# Replace an existing PDF with a new version
remarkable-sync replace <remarkable_path> <new_pdf_path>

# Example:
remarkable-sync replace "Work/Report" new_report.pdf
```

This will update the PDF while preserving its location and name in Remarkable Cloud.

## How It Works

The tool uses the Remarkable Cloud API v3 to interact with your account:

1. **Authentication**: Uses device token authentication with token refresh
2. **Content-Addressable Storage**: Files are stored using SHA256 hashes
3. **File Components**: Each document consists of multiple components:
   - `.metadata` - File metadata (name, parent folder, timestamps)
   - `.content` - Document structure (page count, settings)
   - `.pdf` - The actual PDF file
   - `.pagedata` - Page-specific data

4. **Syncing**: Downloads files and maintains a local index for faster access
5. **Uploading**: Creates all required components, uploads them, and updates the root listing

## File Structure

After running `setup` or `sync`, the tool creates:

- `config.json` - Configuration with device token and root key
- `index.json` - Cached index of all files (rebuilt as needed)
- `fs_map.json` - Map of file paths to IDs (rebuilt as needed)

## Testing

The project includes unit tests for core functionality:

```bash
# Run all tests
cargo test

# Run with output
cargo test -- --nocapture
```

Tests cover:
- SHA256 hash calculation
- CRC32C checksum generation
- UUID generation
- Timestamp formatting
- PDF content structure creation
- Metadata generation

## TODO

- Incremental sync (only pull files that have changed)
- Better error handling and recovery
- Folder creation
- Support for notebook files (not just PDFs)
- File deletion
- Batch operations
- Progress indicators for large uploads


## References

Much of the credit for understanding remarkable cloud api v3 goes to [erikbrinkman](https://github.com/erikbrinkman/rmapi-js/blob/main/src/index.ts) and [psanford](https://github.com/psanford/remarkablecloud). `api_ref.txt` is mostly psanford's notes, with a few additions as I conduct my own research.