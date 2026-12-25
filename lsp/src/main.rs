use dashmap::DashMap;
use line_index::{LineCol, LineIndex, TextRange, TextSize, WideEncoding};
use std::backtrace::Backtrace;
use std::collections::{HashMap, HashSet};
use std::fs::OpenOptions;
use std::io::Write;
use std::ops::Range;
use std::{backtrace, panic};
use tower_lsp::jsonrpc::Result;
use tower_lsp::lsp_types::{self, *};
use tower_lsp::{Client, LanguageServer, LspService, Server};
use zc::lexer::types::TokenType;
use zc::parser::node::{Node, SymbolRef};
// Replace these imports with your actual compiler module paths/types
use zc::{lexer, parser};

use crate::map_token::map_token_type;
use zc::analyzer::Analyzer;
use zc::analyzer::symbol::{self, Store, SymbolStore, SymbolType};
use zc::lexer::types::TokenType;
use zc::parser::node::{Node, SymbolRef};
// Replace these imports with your actual compiler module paths/types
use zc::{analyzer, lexer, parser};

use crate::map_token::map_token_type;
use crate::offset_mapping::check_offset_to_node;

/// Cached analysis state for a single open file
struct DocumentState {
    source: String,
    line_index: LineIndex,
    fn_calls: HashSet<(u32, u32)>,
    fn_decls: HashSet<(u32, u32)>,
    fn_refs: HashMap<(u32, usize), (u32, u32)>,
    // Store your AST / Sema symbol table here so `hover` and `goto_definition`
    // can query it without re-parsing on every mouse move:
    ast: Box<parser::node::Node>,
    symbols: SymbolStore<symbol::Key, symbol::Value>,
}
mod map_token;
mod offset_mapping;

struct Backend {
    client: Client,
    documents: DashMap<Url, DocumentState>,
}
const LEGEND_TYPES: &[SemanticTokenType] = &[
    SemanticTokenType::KEYWORD,  // 0
    SemanticTokenType::NUMBER,   // 1
    SemanticTokenType::STRING,   // 2
    SemanticTokenType::OPERATOR, // 3
    SemanticTokenType::VARIABLE, // 4 (identifiers)
    SemanticTokenType::COMMENT,  // 5
    SemanticTokenType::TYPE,     // 6
    SemanticTokenType::FUNCTION, // 7
];
const LEGEND_MODIFIERS: &[SemanticTokenModifier] = &[SemanticTokenModifier::DECLARATION];

#[tower_lsp::async_trait]
impl LanguageServer for Backend {
    async fn initialize(&self, _: InitializeParams) -> Result<InitializeResult> {
        self.client
            .show_message(MessageType::LOG, "Initializing")
            .await;
        Ok(InitializeResult {
            capabilities: ServerCapabilities {
                // Editor sends the full file text on open and every edit
                text_document_sync: Some(TextDocumentSyncCapability::Kind(
                    TextDocumentSyncKind::FULL,
                )),
                semantic_tokens_provider: Some(
                    SemanticTokensServerCapabilities::SemanticTokensOptions(
                        SemanticTokensOptions {
                            legend: SemanticTokensLegend {
                                token_types: LEGEND_TYPES.to_vec(),
                                token_modifiers: LEGEND_MODIFIERS.to_vec(),
                            },
                            full: Some(SemanticTokensFullOptions::Bool(true)),
                            range: None,
                            ..Default::default()
                        },
                    ),
                ),
                hover_provider: Some(HoverProviderCapability::Simple(true)),
                // definition_provider: Some(OneOf::Left(true)),
                ..Default::default()
            },
            server_info: Some(ServerInfo {
                name: "z-lsp".to_string(),
                version: Some(env!("CARGO_PKG_VERSION").to_string()),
            }),
        })
    }

    async fn initialized(&self, _: InitializedParams) {
        self.client
            .show_message(MessageType::INFO, "Initializied")
            .await;
        self.client
            .log_message(MessageType::INFO, "z-lsp initialized")
            .await;
    }
    async fn semantic_tokens_full(
        &self,
        params: SemanticTokensParams,
    ) -> Result<Option<SemanticTokensResult>> {
        self.client
            .show_message(MessageType::INFO, "semantic tokens full")
            .await;
        let uri = &params.text_document.uri;
        let Some(doc) = self.documents.get(uri) else {
            return Ok(None);
        };

        let mut tokenizer = lexer::Tokenizer::new(&doc.source);
        let mut data = Vec::new();
        let mut prev_line: u32 = 0;
        let mut prev_col: u32 = 0;

        loop {
            let token = tokenizer.next_token();
            if token.kind == TokenType::EOF {
                break;
            }
            // Convert your 1-indexed line/col to 0-indexed LSP coordinates
            // (remove `- 1` if your lexer already starts at 0)
            let length = token.pointer.chars().count() as u32;
            let line = (token.line as u32).saturating_sub(1);
            let col = (token.col as u32).saturating_sub(1);
            if token.kind == TokenType::Ident {
                eprintln!("{} {line} {col}: calls: {:?}", token.pointer, doc.fn_calls);
            }
            let (token_type_op, modifier) = if token.kind == TokenType::Ident {
                if doc.fn_decls.contains(&(line, col)) {
                    (Some(7), 1)
                } else if doc.fn_calls.contains(&(line, col)) {
                    (Some(7), 0)
                } else {
                    (Some(4), 0)
                }
            } else {
                (map_token_type(&token.kind), 0)
            };
            if token_type_op.is_none() {
                continue;
            }
            let token_type = token_type_op.unwrap();

            if length == 0 {
                continue;
            }

            let delta_line = line.saturating_sub(prev_line);
            let delta_start = if delta_line == 0 {
                col.saturating_sub(prev_col)
            } else {
                col
            };

            data.push(SemanticToken {
                delta_line,
                delta_start,
                length,
                token_type,
                token_modifiers_bitset: modifier,
            });

            prev_line = line;
            prev_col = col;
        }
        Ok(Some(SemanticTokensResult::Tokens(SemanticTokens {
            result_id: None,
            data,
        })))
    }

    async fn did_open(&self, params: DidOpenTextDocumentParams) {
        self.analyze_and_publish(params.text_document.uri, params.text_document.text)
            .await;
    }

    async fn did_change(&self, mut params: DidChangeTextDocumentParams) {
        if let Some(change) = params.content_changes.pop() {
            self.analyze_and_publish(params.text_document.uri, change.text)
                .await;
        }
    }

    async fn did_close(&self, params: DidCloseTextDocumentParams) {
        // Free memory and clear squiggles when a tab is closed
        self.documents.remove(&params.text_document.uri);
        self.client
            .publish_diagnostics(params.text_document.uri, Vec::new(), None)
            .await;
    }

    async fn hover(&self, params: HoverParams) -> Result<Option<Hover>> {
        let uri = &params.text_document_position_params.text_document.uri;
        let pos = params.text_document_position_params.position;

        let Some(doc) = self.documents.get(uri) else {
            return Ok(None);
        };

        let Some(offset) = lsp_pos_to_byte_offset(&doc.line_index, pos) else {
            return Ok(None);
        };

        // TODO: Look up `offset` in your cached AST / Sema symbol table.
        // Placeholder response showing the byte offset under the cursor:
        Ok(Some(Hover {
            contents: HoverContents::Markup(MarkupContent {
                kind: MarkupKind::Markdown,
                value: format!("Cursor at byte offset `{offset}`"),
            }),
            range: None,
        }));
        let r = check_offset_to_node(
            &doc.ast,
            (pos.line + 1) as usize,
            (pos.character + 1) as usize,
        );
        eprintln!("Get hover ref {:?}", r);
        if let Some(re) = r {
            let sym = doc.symbols.get_value(re.depth, re.id);
            if sym.is_some() {
                let un_sym = sym.unwrap();
                let s = un_sym.lock().unwrap();
                let ty = s.get_type();
                return Ok(Some(Hover {
                    contents: HoverContents::Markup(MarkupContent {
                        kind: MarkupKind::Markdown,
                        value: format!(
                            "type: {:?}",
                            if ty.is_some() {
                                ty.clone().unwrap()
                            } else {
                                SymbolType::Uninitialized
                            }
                        ),
                    }),
                    range: None,
                }));
            }
        }
        Ok(None)
    }
    async fn goto_definition(
        &self,
        params: GotoDefinitionParams,
    ) -> Result<Option<GotoDefinitionResponse>> {
        let uri = params.text_document_position_params.text_document.uri;
        let pos = params.text_document_position_params.position;

        let Some(doc) = self.documents.get(&uri) else {
            return Ok(None);
        };

        let Some(offset) = lsp_pos_to_byte_offset(&doc.line_index, pos) else {
            return Ok(None);
        };
        Ok(None)
    }

    async fn shutdown(&self) -> Result<()> {
        self.client
            .show_message(MessageType::INFO, "rtopping")
            .await;
        Ok(())
    }
}
fn check_ast_for_funs<'a, 'b>(
    n: &'a Box<Node>,
    fn_decls: &'b mut HashSet<(u32, u32)>,
    fn_calls: &'b mut HashSet<(u32, u32)>,
    fn_refs: &'b mut HashMap<(u32, usize), (u32, u32)>,
) {
    match &**n {
        Node::Block { statements, .. } | Node::Program { statements, .. } => {
            for stmt in statements {
                check_ast_for_funs(&stmt, fn_decls, fn_calls, fn_refs);
            }
        }
        Node::FunctionDecl { block, decl, .. } => {
            let range = decl.info.range();
            let span = range.start;
            let line = (span.row as u32).saturating_sub(1);
            let col = (span.col as u32).saturating_sub(1);
            fn_decls.insert((line, col));
            if let Some(SymbolRef { id, depth }) = decl.r {
                fn_refs.insert((id, depth), (line, col));
            }
            check_ast_for_funs(block, fn_decls, fn_calls, fn_refs);
        }
        Node::CallExpr { args, ident, .. } => {
            if let Node::IdentExpr { info, .. } = &**ident {
                let range = info.range();
                let span = range.start;
                fn_calls.insert((
                    (span.row as u32).saturating_sub(1),
                    (span.col as u32).saturating_sub(1),
                ));
            }
            for arg in args {
                check_ast_for_funs(arg, fn_decls, fn_calls, fn_refs);
            }
        }
        Node::BinaryExpr { left, right, .. } => {
            check_ast_for_funs(left, fn_decls, fn_calls, fn_refs);
            check_ast_for_funs(right, fn_decls, fn_calls, fn_refs);
        }
        Node::UnaryExpr { node, .. } | Node::ReturnExpr { node, .. } => {
            check_ast_for_funs(node, fn_decls, fn_calls, fn_refs);
        }
        Node::AssignStmt { value, .. }
        | Node::ConstDecl { value, .. }
        | Node::LetDecl { value, .. } => {
            check_ast_for_funs(value, fn_decls, fn_calls, fn_refs);
        }
        _ => {}
    }
}
fn check_ast_for_errors<'a, 'b>(n: &'a Box<Node>, errors: &'b mut Vec<&'a Box<Node>>) {
    match &**n {
        Node::Block { statements, .. } | Node::Program { statements, .. } => {
            for stmt in statements {
                check_ast_for_errors(&stmt, errors)
            }
        }
        Node::UnaryExpr { node, .. } | Node::ReturnExpr { node, .. } => {
            check_ast_for_errors(node, errors);
        }
        Node::BinaryExpr { left, right, .. } => {
            check_ast_for_errors(left, errors);
            check_ast_for_errors(right, errors);
        }
        Node::FunctionDecl { block, .. } => {
            check_ast_for_errors(block, errors);
        }
        Node::CallExpr { ident, args, .. } => {
            check_ast_for_errors(ident, errors);
            for arg in args {
                check_ast_for_errors(arg, errors);
            }
        }
        Node::AssignStmt { ident, value, .. } => {
            check_ast_for_errors(ident, errors);
            check_ast_for_errors(value, errors);
        }
        Node::ConstDecl { value, .. } | Node::LetDecl { value, .. } => {
            check_ast_for_errors(value, errors);
        }
        Node::Error { .. } => {
            errors.push(n);
        }
        _ => {}
    }
}

impl Backend {
    async fn analyze_and_publish(&self, uri: Url, source: String) {
        let line_index = LineIndex::new(&source);
        let mut diagnostics = Vec::new();
        // 1. Run your compiler frontend (adapt signatures to your crate)
        let mut parser = parser::Parser::new(&source);
        let mut ast = Box::new(parser.parse());
        let mut analyzer = Analyzer::new();
        analyzer.scope_check(&mut ast);
        let sema_errors = analyzer.get_errors();
        let symbols = analyzer.tables;
        let ast_clone = ast.clone();
        let mut errors = vec![];
        let mut fn_decls = HashSet::new();
        let mut fn_calls = HashSet::new();
        let mut fn_refs = HashMap::new();
        check_ast_for_funs(&ast_clone, &mut fn_decls, &mut fn_calls, &mut fn_refs);
        check_ast_for_errors(&ast_clone, &mut errors);
        let base = source.as_ptr() as usize;
        for n in errors {
            match &**n {
                Node::Error { err } => {
                    let token_start_byte = err.pointer.as_ptr() as usize - base;

                    let (start_pos, end_pos) = {
                        let end_span = err.range.end;
                        // Start AFTER the token (excluding `err.pointer` itself)
                        let after_token_byte = token_start_byte + err.pointer.len();
                        let start_lc = line_index.line_col(TextSize::from(after_token_byte as u32));
                        let start_pos = utf8_line_col_to_lsp_pos(&line_index, start_lc);

                        let end_lc = LineCol {
                            line: (end_span.row as u32).saturating_sub(1),
                            col: (end_span.col as u32).saturating_sub(1),
                        };
                        let end_pos = utf8_line_col_to_lsp_pos(&line_index, end_lc);

                        (start_pos, end_pos)
                    };
                    // else {
                    //     // Single-token error: highlight the token itself
                    //     let start_lc = line_index.line_col(TextSize::from(token_start_byte as u32));
                    //     let end_lc = line_index.line_col(TextSize::from(
                    //         (token_start_byte + err.pointer.len()) as u32,
                    //     ));
                    //     (
                    //         utf8_line_col_to_lsp_pos(&line_index, start_lc),
                    //         utf8_line_col_to_lsp_pos(&line_index, end_lc),
                    //     )
                    // };
                    eprintln!("IN NODE::ERROR {:?} {:?}", err, start_pos..end_pos);
                    diagnostics.push(Diagnostic {
                        range: lsp_types::Range::new(start_pos, end_pos),
                        severity: Some(DiagnosticSeverity::ERROR),
                        source: Some("z".to_string()),
                        message: err.message(),
                        ..Default::default()
                    });
                }
                _ => {}
            }
        }
        for err in sema_errors {
            let (start_pos, end_pos) = {
                let end_span = err.range.end;
                let start_span = err.range.start;

                let start_lc = LineCol {
                    line: (start_span.row as u32).saturating_sub(1),
                    col: (start_span.col as u32).saturating_sub(1),
                };
                let start_pos = utf8_line_col_to_lsp_pos(&line_index, start_lc);

                let end_lc = LineCol {
                    line: (end_span.row as u32).saturating_sub(1),
                    col: (end_span.col as u32).saturating_sub(1),
                };
                let end_pos = utf8_line_col_to_lsp_pos(&line_index, end_lc);

                (start_pos, end_pos)
            };
            diagnostics.push(Diagnostic {
                range: lsp_types::Range::new(start_pos, end_pos),
                severity: Some(DiagnosticSeverity::ERROR),
                source: Some("z".to_string()),
                message: err.message,
                ..Default::default()
            });
        }
        // let analyzer = Analyzer::new();
        // let d = analyzer.scope_check(&mut ast);

        // // 2. Convert compiler errors (byte spans) into LSP Diagnostics
        // for err in parse_errors.into_iter().chain(sema_errors) {
        //     diagnostics.push(Diagnostic {
        //         range: byte_span_to_lsp_range(&line_index, err.span),
        //         severity: Some(DiagnosticSeverity::ERROR),
        //         source: Some("z".to_string()),
        //         message: err.message,
        //         ..Default::default()
        //     });
        // }

        // 3. Cache document state for queries (hover, definition, completion)
        self.documents.insert(
            uri.clone(),
            DocumentState {
                source,
                line_index,
                fn_calls,
                fn_decls,
                fn_refs,
                ast,
                symbols,
            },
        );

        // 4. Push diagnostics to the editor
        self.client
            .publish_diagnostics(uri, diagnostics, None)
            .await;
        let _ = self.client.semantic_tokens_refresh().await;
    }
}
fn utf8_line_col_to_lsp_pos(line_index: &LineIndex, lc: LineCol) -> Position {
    let wide = line_index
        .to_wide(WideEncoding::Utf16, lc)
        .unwrap_or(line_index::WideLineCol {
            line: lc.line,
            col: lc.col,
        });
    Position::new(wide.line, wide.col)
}

// --- Coordinate Conversion Helpers (Byte Offsets <-> LSP Line/Col) ---

fn byte_span_to_lsp_range(line_index: &LineIndex, span: Range<usize>) -> lsp_types::Range {
    let start_utf8 = line_index.line_col(TextSize::from(span.start as u32));
    let end_utf8 = line_index.line_col(TextSize::from(span.end as u32));

    let start = line_index
        .to_wide(WideEncoding::Utf16, start_utf8)
        .unwrap_or_else(|| line_index::WideLineCol {
            line: start_utf8.line,
            col: start_utf8.col,
        });
    let end = line_index
        .to_wide(WideEncoding::Utf16, end_utf8)
        .unwrap_or_else(|| line_index::WideLineCol {
            line: end_utf8.line,
            col: end_utf8.col,
        });

    lsp_types::Range {
        start: Position::new(start.line, start.col),
        end: Position::new(end.line, end.col),
    }
}

fn lsp_pos_to_byte_offset(line_index: &LineIndex, pos: Position) -> Option<usize> {
    let offset = line_index.offset(LineCol {
        line: pos.line,
        col: pos.character,
    })?;
    Some(usize::from(offset))
}
fn line_start_byte(src: &String, byte_offset: usize) -> usize {
    match src[..byte_offset].rfind('\n') {
        Some(e) => e + 1,
        None => 0,
    }
}

#[tokio::main]
async fn main() {
    panic::set_hook(Box::new(|info| {
        let backtrace = Backtrace::force_capture();
        if let Ok(mut file) = OpenOptions::new()
            .create(true)
            .append(false)
            .open("/tmp/z-lsp-panic.log")
        {
            let _ = writeln!(file, "PANIC: {info}\nBacktrace:\n{backtrace}");
        }
    }));
    let stdin = tokio::io::stdin();
    let stdout = tokio::io::stdout();

    let (service, socket) = LspService::new(|client| Backend {
        client,
        documents: DashMap::new(),
    });
    Server::new(stdin, stdout, socket).serve(service).await;
    std::process::exit(0);
}

#[cfg(test)]
mod tests;
