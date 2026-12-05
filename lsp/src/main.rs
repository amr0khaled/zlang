use dashmap::DashMap;
use line_index::{LineCol, LineIndex, TextRange, TextSize};
use std::ops::Range;
use tower_lsp::jsonrpc::Result;
use tower_lsp::lsp_types::*;
use tower_lsp::{Client, LanguageServer, LspService, Server};
use zc::analyzer::Analyzer;

// Replace these imports with your actual compiler module paths/types
use zc::{analyzer, lexer, parser};

/// Cached analysis state for a single open file
struct DocumentState {
    source: String,
    line_index: LineIndex,
    // Store your AST / Sema symbol table here so `hover` and `goto_definition`
    // can query it without re-parsing on every mouse move:
    // ast: parser::Ast,
    // symbols: sema::SymbolTable,
}

struct Backend {
    client: Client,
    documents: DashMap<Url, DocumentState>,
}

#[tower_lsp::async_trait]
impl LanguageServer for Backend {
    async fn initialize(&self, _: InitializeParams) -> Result<InitializeResult> {
        Ok(InitializeResult {
            capabilities: ServerCapabilities {
                // Editor sends the full file text on open and every edit
                text_document_sync: Some(TextDocumentSyncCapability::Kind(
                    TextDocumentSyncKind::FULL,
                )),
                hover_provider: Some(HoverProviderCapability::Simple(true)),
                definition_provider: Some(OneOf::Left(true)),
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

        // 1. Run your compiler frontend (adapt signatures to your crate)
        let parser = parser::Parser::new(&source);
        let ast = Box::new(parser.parse());
        let analyzer = Analyzer::new();
        let d = analyzer.scope_check(&mut ast);

        // 2. Convert compiler errors (byte spans) into LSP Diagnostics
        for err in parse_errors.into_iter().chain(sema_errors) {
            diagnostics.push(Diagnostic {
                range: byte_span_to_lsp_range(&line_index, err.span),
                severity: Some(DiagnosticSeverity::ERROR),
                source: Some("z".to_string()),
                message: err.message,
                ..Default::default()
            });
        }

        // 3. Cache document state for queries (hover, definition, completion)
        self.documents
            .insert(uri.clone(), DocumentState { source, line_index });

        // 4. Push diagnostics to the editor
        self.client
            .publish_diagnostics(uri, diagnostics, None)
            .await;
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
