use std::{
    collections::{HashMap, HashSet},
    fs,
    time::UNIX_EPOCH,
};

use ignore::Walk;
use tantivy::{
    DocAddress, Document, Index, IndexWriter, Score, TantivyDocument, Term,
    collector::TopDocs,
    directory::MmapDirectory,
    doc,
    query::QueryParser,
    schema::{FAST, INDEXED, STORED, STRING, Schema, TEXT},
};
use xxhash_rust::xxh3;

fn main() {
    let mut schema_builder = Schema::builder();
    let doc_id = schema_builder.add_u64_field("id", FAST | STORED | INDEXED);
    let modified = schema_builder.add_u64_field("modified", FAST | STORED);
    let path = schema_builder.add_text_field("path", STRING | STORED);
    let title = schema_builder.add_text_field("title", TEXT | STORED);
    let contents = schema_builder.add_text_field("contents", TEXT);

    let schema = schema_builder.build();

    let index_dir = "/Users/Alessio/.local/share/sunspot/tantivy";
    fs::create_dir_all(index_dir).unwrap();

    let index =
        Index::open_or_create(MmapDirectory::open(index_dir).unwrap(), schema.clone()).unwrap();
    // let index = Index::create_in_ram(schema.clone());

    let mut index_writer: IndexWriter = index.writer(100_000_000).unwrap();
    let reader = index.reader().unwrap();
    let searcher = reader.searcher();

    let mut existing_docs: HashMap<u64, u64> = HashMap::new();
    for segment_reader in searcher.segment_readers() {
        let id_reader = segment_reader.fast_fields().u64("id").unwrap();
        let mod_reader = segment_reader.fast_fields().u64("modified").unwrap();

        for doc_num in segment_reader.doc_ids_alive() {
            let id_val = id_reader.values.get_val(doc_num);
            let mod_val = mod_reader.values.get_val(doc_num);
            existing_docs.insert(id_val, mod_val);
        }
    }

    let mut seen_ids: HashSet<u64> = HashSet::new();
    let mut updated_count = 0;

    for result in Walk::new("/Users/Alessio/sacred_code/") {
        let Ok(entry) = result else { continue };

        // No non-files allowed
        if !entry.file_type().map_or(false, |ft| ft.is_file()) {
            continue;
        }
        let p = entry.path();
        let Ok(metadata) = entry.metadata() else {
            continue;
        };

        if metadata.len() > 5_000_000 {
            continue;
        }

        let mod_secs = metadata
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);

        let abs_path = fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        let hash = xxh3::xxh3_64(abs_path.as_os_str().as_encoded_bytes());
        seen_ids.insert(hash);

        if let Some(&indexed_mod) = existing_docs.get(&hash) {
            if indexed_mod == mod_secs {
                continue;
            }
            // File changed: remove old version before re-adding
            index_writer.delete_term(Term::from_field_u64(doc_id, hash));
        }

        // Filters out binary files
        let Ok(file_contents) = fs::read_to_string(p) else {
            continue;
        };

        let path_str = abs_path.to_string_lossy();

        // This can change in the future, if we index, say emails or text messages
        let file_title = abs_path.file_name().unwrap().to_string_lossy().to_string();

        println!("{}", path_str);
        updated_count += 1;

        index_writer
            .add_document(doc!(
                doc_id => hash,
                modified => mod_secs,
                path => path_str.to_string(),
                title => file_title,
                contents => file_contents
            ))
            .unwrap();
    }

    for old_id in existing_docs.keys() {
        if !seen_ids.contains(old_id) {
            index_writer.delete_term(Term::from_field_u64(doc_id, *old_id));
        }
    }

    if updated_count > 0 {
        index_writer.commit().unwrap();
        reader.reload().unwrap();
    }

    let searcher = reader.searcher();
    let query_parser = QueryParser::for_index(&index, vec![title, contents]);

    // QueryParser may fail if the query is not in the right
    // format. For user facing applications, this can be a problem.
    // A ticket has been opened regarding this problem.
    let (query, _errors) = query_parser.parse_query_lenient("yes");

    // Perform search.
    // `topdocs` contains the 10 most relevant doc ids, sorted by decreasing scores...
    let top_docs: Vec<(Score, DocAddress)> = searcher
        .search(&query, &TopDocs::with_limit(10).order_by_score())
        .unwrap();

    for (_score, doc_address) in top_docs {
        // Retrieve the actual content of documents given its `doc_address`.
        let retrieved_doc = searcher.doc::<TantivyDocument>(doc_address).unwrap();
        println!("{}", retrieved_doc.to_json(&schema));
    }
}
