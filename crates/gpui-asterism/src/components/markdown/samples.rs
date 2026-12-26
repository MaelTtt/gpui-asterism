//! Compares the parser with Astryx's on `parity/markdown.json`, which
//! `tools/token-export/markdown.mjs` writes.

use serde_json::{Value, json};

use super::{
    ast::{Align, Block, Inline},
    parser::{ParseOptions, parse},
    streaming::parse_streaming,
};

fn inlines(nodes: &[Inline]) -> Vec<Value> {
    nodes.iter().map(inline).collect()
}

/// A node as the samples write it: its name, what it holds, its children.
fn node(head: Value, children: Vec<Value>) -> Value {
    let Value::Array(mut head) = head else {
        unreachable!("a node's head is an array");
    };
    head.extend(children);
    Value::Array(head)
}

fn inline(node_: &Inline) -> Value {
    match node_ {
        Inline::Text(text) => json!(text),
        Inline::Code(text) => json!(["code", text]),
        Inline::Math(text) => json!(["math", text]),
        Inline::Strong(content) => node(json!(["strong"]), inlines(content)),
        Inline::Emphasis(content) => node(json!(["emphasis"]), inlines(content)),
        Inline::Delete(content) => node(json!(["delete"]), inlines(content)),
        Inline::Link { url, content } => node(json!(["link", url]), inlines(content)),
        Inline::Image { url, alt } => json!(["image", url, alt]),
        Inline::Citation(source) => json!(["citation", source]),
        Inline::Break => json!(["break"]),
    }
}

fn blocks(nodes: &[Block]) -> Vec<Value> {
    nodes.iter().map(block).collect()
}

fn block(node_: &Block) -> Value {
    match node_ {
        Block::Paragraph(content) => node(json!(["paragraph"]), inlines(content)),
        Block::Heading { depth, content } => node(json!(["heading", depth]), inlines(content)),
        Block::Code {
            language,
            is_diff,
            text,
        } => {
            // Astryx's parser names a diff "diff" and leaves its language to
            // what draws it.
            let language = if *is_diff {
                "diff"
            } else {
                language.as_deref().unwrap_or("plaintext")
            };
            json!(["codeblock", language, text])
        }
        Block::Math(text) => json!(["math", text]),
        Block::Quote(content) => node(json!(["quote"]), blocks(content)),
        Block::List(list) => node(
            json!(["list", list.start]),
            list.items
                .iter()
                .map(|item| node(json!([item.checked]), blocks(&item.blocks)))
                .collect(),
        ),
        Block::Table(table) => {
            let align: Vec<_> = table
                .align
                .iter()
                .map(|align| {
                    align.map(|align| match align {
                        Align::Left => "left",
                        Align::Center => "center",
                        Align::Right => "right",
                    })
                })
                .collect();
            let row = |row: &Vec<Vec<Inline>>| {
                Value::Array(row.iter().map(|cell| inlines(cell).into()).collect())
            };
            node(
                json!(["table", align]),
                std::iter::once(&table.header)
                    .chain(&table.rows)
                    .map(row)
                    .collect(),
            )
        }
        Block::Rule => json!(["rule"]),
        Block::Image { url, alt } => json!(["image", url, alt]),
    }
}

#[test]
fn trees_match_astryx() {
    let path = std::env::var("MARKDOWN_SAMPLES").unwrap_or_else(|_| {
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../parity/markdown.json").to_owned()
    });
    let samples: Vec<(String, String, Value)> =
        serde_json::from_str(&std::fs::read_to_string(path).expect("parity/markdown.json"))
            .expect("samples");
    let mut wrong = Vec::new();
    for (source, flags, expected) in &samples {
        let options = ParseOptions {
            sources: match flags.contains('c') {
                true => ["src", "1"].map(str::to_owned).into(),
                false => Default::default(),
            },
            autolink: flags.contains('a'),
            math: flags.contains('m'),
        };
        let found = Value::from(blocks(&if flags.contains('s') {
            parse_streaming(source, &options)
        } else {
            parse(source, &options)
        }));
        if found != *expected {
            wrong.push(format!(
                "{source:?} ({flags})\n  Astryx {expected}\n  found  {found}"
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of {} differ:\n{}",
        wrong.len(),
        samples.len(),
        wrong[..wrong.len().min(20)].join("\n")
    );
}
