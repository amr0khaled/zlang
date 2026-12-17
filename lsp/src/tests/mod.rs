use super::*;
use dashmap::DashMap;
use tower_lsp::LanguageServer;
use tower_lsp::lsp_types::*;

#[tokio::test]
async fn test_lsp_initialize_and_shutdown() {
    let (service, _socket) = LspService::new(|client| Backend {
        client,
        documents: DashMap::new(),
    });
    let server = service.inner();

    let init_result = server
        .initialize(InitializeParams::default())
        .await
        .expect("initialize failed");
    assert_eq!(init_result.server_info.as_ref().unwrap().name, "z-lsp");

    server.shutdown().await.expect("shutdown failed");
}

#[tokio::test]
async fn test_lsp_did_change_and_close() {
    let (service, _socket) = LspService::new(|client| Backend {
        client,
        documents: DashMap::new(),
    });
    let server = service.inner();

    let uri = Url::parse("file:///change.z").unwrap();
    server
        .did_open(DidOpenTextDocumentParams {
            text_document: TextDocumentItem {
                uri: uri.clone(),
                language_id: "z".to_string(),
                version: 1,
                text: "fn foo() {}".to_string(),
            },
        })
        .await;

    server
        .did_change(DidChangeTextDocumentParams {
            text_document: VersionedTextDocumentIdentifier {
                uri: uri.clone(),
                version: 2,
            },
            content_changes: vec![TextDocumentContentChangeEvent {
                range: None,
                range_length: None,
                text: "fn bar() {}".to_string(),
            }],
        })
        .await;

    server
        .did_close(DidCloseTextDocumentParams {
            text_document: TextDocumentIdentifier { uri: uri.clone() },
        })
        .await;

    assert!(server.documents.get(&uri).is_none());
}

#[tokio::test]
async fn test_lsp_hover() {
    let (service, _socket) = LspService::new(|client| Backend {
        client,
        documents: DashMap::new(),
    });
    let server = service.inner();

    let uri = Url::parse("file:///hover.z").unwrap();
    server
        .did_open(DidOpenTextDocumentParams {
            text_document: TextDocumentItem {
                uri: uri.clone(),
                language_id: "z".to_string(),
                version: 1,
                text: "let x = 10;".to_string(),
            },
        })
        .await;

    let hover = server
        .hover(HoverParams {
            text_document_position_params: TextDocumentPositionParams {
                text_document: TextDocumentIdentifier { uri },
                position: Position::new(0, 4),
            },
            work_done_progress_params: Default::default(),
        })
        .await
        .expect("hover failed");

    assert!(hover.is_some());
}
