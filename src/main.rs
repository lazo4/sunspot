use std::fs;

use tantivy::{
    Index,
    directory::MmapDirectory,
    schema::{FAST, INDEXED, STORED, STRING, Schema, TEXT},
};

fn main() {
    let mut schema_builder = Schema::builder();
    let doc_id = schema_builder.add_u64_field("id", FAST | STORED | INDEXED);
    let path = schema_builder.add_text_field("path", STRING | STORED);
    let title = schema_builder.add_text_field("title", TEXT | STORED);
    let contents = schema_builder.add_text_field("contents", TEXT);

    let schema = schema_builder.build();

    let index_dir = "/Users/Alessio/.local/share/sunspot/tantivy";
    fs::create_dir_all(index_dir).unwrap();

    let mut index = Index::open_or_create(MmapDirectory::open(index_dir).unwrap(), schema).unwrap();
}
