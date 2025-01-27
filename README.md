# Remarkable Sync

This is a tool to sync files between the Remarkable Cloud and a local directory.

Mainly this is a learning exercise to give me a pratical project to learn rust. I might turn it into a more useful tool in the future.

## Usage

Currently, the only supported operation is pulling all files and pulling a specific file, given the file path on the Remarkable Cloud.

```
cargo run setup <code> [--pull <destination_path>]
cargo run sync # pull all files
cargo run pull <file_path> <destination_path>

```

## TODO

- Get a file
- Handle errors
- Update sync to only pull files that have changed since the last sync

Eventually want to update this to enable converting files to other formats and editing files. TBD.


## References

Much of the credit for understanding remarkable cloud api v3 goes to [erikbrinkman](https://github.com/erikbrinkman/rmapi-js/blob/main/src/index.ts) and [psanford](https://github.com/psanford/remarkablecloud). `api_ref.txt` is mostly psanford's notes, with a few additions as I conduct my own research.