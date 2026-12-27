use std::fs;

use ignore::Walk;
use tantivy::{
    DocAddress, Document, Index, IndexWriter, Score, TantivyDocument,
    collector::TopDocs,
    directory::MmapDirectory,
    doc,
    query::QueryParser,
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

    // let mut index = Index::open_or_create(MmapDirectory::open(index_dir).unwrap(), schema).unwrap();
    let index = Index::create_in_ram(schema.clone());

    let mut index_writer: IndexWriter = index.writer(100_000_000).unwrap();

    for result in Walk::new("./") {
        let Ok(entry) = result else { continue };

        // No non-files allowed
        if !entry.file_type().map_or(false, |ft| ft.is_file()) {
            continue;
        }

        let p = entry.path();

        // Filters out binary files
        let Ok(file_contents) = fs::read_to_string(p) else {
            continue;
        };

        let abs_path = fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        let path_str = abs_path.to_string_lossy();

        println!("{}", path_str);

        index_writer.add_document(doc!(doc_id => 0u64, path => path_str.to_string(), title => abs_path.file_name().unwrap().to_string_lossy().to_string(), contents => file_contents)).unwrap();
    }

    index_writer.commit().unwrap();

    let reader = index.reader().unwrap();

    let searcher = reader.searcher();

    let query_parser = QueryParser::for_index(&index, vec![title, contents]);

    // QueryParser may fail if the query is not in the right
    // format. For user facing applications, this can be a problem.
    // A ticket has been opened regarding this problem.
    let query = query_parser.parse_query("dependencies").unwrap();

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
