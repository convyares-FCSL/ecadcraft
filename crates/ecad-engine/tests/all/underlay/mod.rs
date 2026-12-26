//! Drawings from 3D: the DXF reader with the underlay's caps, and the underlay commands from files.
mod changes;
mod commands;
mod dxf_reader;
mod exchange_folder;
mod locations;

/// What a map says of the DXF it was written with.
fn mark(dxf: &str) -> serde_json::Value {
    let hash = ecad_model::objects::underlay::AssetHash(ecad_file::schema::asset_hash(dxf.as_bytes()));
    serde_json::json!({"bytes": dxf.len(), "sha256": hash.hex()})
}
