use dashmap::DashMap;
use line_index::{LineCol, LineIndex, TextRange, TextSize};
use std::ops::Range;
use tower_lsp::jsonrpc::Result;
use tower_lsp::lsp_types::{self, *};
use tower_lsp::{Client, LanguageServer, LspService, Server};
use zc::analyzer::Analyzer;
use zc::lexer::types::TokenType;
// Replace these imports with your actual compiler module paths/types
use zc::{analyzer, lexer, parser};

use crate::map_token::map_token_type;

/// Cached analysis state for a single open file
struct DocumentState {
    source: String,
    line_index: LineIndex,
    // Store your AST / Sema symbol table here so `hover` and `goto_definition`
    // can query it without re-parsing on every mouse move:
    // ast: parser::Ast,
    // symbols: sema::SymbolTable,
}
mod map_token;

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
];

#[tower_lsp::async_trait]
impl LanguageServer for Backend {
    async fn initialize(&self, _: InitializeParams) -> Result<InitializeResult> {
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
                                token_modifiers: vec![],
                            },
                            full: Some(SemanticTokensFullOptions::Bool(true)),
                            range: None,
                            ..Default::default()
                        },
                    ),
                ),
                // hover_provider: Some(HoverProviderCapability::Simple(true)),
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
            .log_message(MessageType::INFO, "z-lsp initialized")
            .await;
    }
    async fn semantic_tokens_full(
        &self,
        params: SemanticTokensParams,
    ) -> Result<Option<SemanticTokensResult>> {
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

            let Some(token_type) = map_token_type(&token.kind) else {
                continue;
            };

            // Convert your 1-indexed line/col to 0-indexed LSP coordinates
            // (remove `- 1` if your lexer already starts at 0)
            let length = token.pointer.chars().count() as u32;
            let line = (token.line as u32).saturating_sub(1);
            let col = (token.col as u32).saturating_sub(1);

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
                token_modifiers_bitset: 0,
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
        }))
    }

    async fn shutdown(&self) -> Result<()> {
        Ok(())
    }
}

impl Backend {
    async fn analyze_and_publish(&self, uri: Url, source: String) {
        let line_index = LineIndex::new(&source);
        let mut diagnostics = Vec::new();

        // // 1. Run your compiler frontend (adapt signatures to your crate)
        // let parser = parser::Parser::new(&source);
        // let ast = Box::new(parser.parse());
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
        self.documents
            .insert(uri.clone(), DocumentState { source, line_index });

        // 4. Push diagnostics to the editor
        self.client
            .publish_diagnostics(uri, diagnostics, None)
            .await;
        let _ = self.client.semantic_tokens_refresh().await;
    }
}

// --- Coordinate Conversion Helpers (Byte Offsets <-> LSP Line/Col) ---

fn byte_span_to_lsp_range(line_index: &LineIndex, span: Range<usize>) -> lsp_types::Range {
    let start = line_index.line_col(TextSize::from(span.start as u32));
    let end = line_index.line_col(TextSize::from(span.end as u32));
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

#[tokio::main]
async fn main() {
    let stdin = tokio::io::stdin();
    let stdout = tokio::io::stdout();

    let (service, socket) = LspService::new(|client| Backend {
        client,
        documents: DashMap::new(),
    });
    Server::new(stdin, stdout, socket).serve(service).await;
}
