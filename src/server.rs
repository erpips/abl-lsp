//! Implémentation du protocole LSP (tower-lsp-server).

use std::sync::OnceLock;

use dashmap::DashMap;
use tower_lsp_server::jsonrpc::Result;
use tower_lsp_server::ls_types::*;
use tower_lsp_server::{Client, LanguageServer};

use crate::analysis::{definition, diagnostics, symbols};
use crate::document::Document;
use crate::line_index::Encoding;

pub struct Backend {
    client: Client,
    docs: DashMap<Uri, Document>,
    encoding: OnceLock<Encoding>,
}

impl Backend {
    pub fn new(client: Client) -> Self {
        Self {
            client,
            docs: DashMap::new(),
            encoding: OnceLock::new(),
        }
    }

    fn encoding(&self) -> Encoding {
        self.encoding.get().copied().unwrap_or_default()
    }

    async fn publish(&self, uri: Uri, version: Option<i32>) {
        // Ne pas garder le verrou de la map pendant l'await.
        let diags = match self.docs.get(&uri) {
            Some(doc) => diagnostics::syntax_diagnostics(&doc),
            None => return,
        };
        self.client.publish_diagnostics(uri, diags, version).await;
    }
}

impl LanguageServer for Backend {
    async fn initialize(&self, params: InitializeParams) -> Result<InitializeResult> {
        let utf8 = params
            .capabilities
            .general
            .as_ref()
            .and_then(|g| g.position_encodings.as_ref())
            .is_some_and(|encs| encs.contains(&PositionEncodingKind::UTF8));
        let enc = if utf8 {
            Encoding::Utf8
        } else {
            Encoding::Utf16
        };
        let _ = self.encoding.set(enc);

        Ok(InitializeResult {
            server_info: Some(ServerInfo {
                name: "abl-lsp".into(),
                version: Some(env!("CARGO_PKG_VERSION").into()),
            }),
            capabilities: ServerCapabilities {
                position_encoding: Some(match enc {
                    Encoding::Utf8 => PositionEncodingKind::UTF8,
                    Encoding::Utf16 => PositionEncodingKind::UTF16,
                }),
                text_document_sync: Some(TextDocumentSyncCapability::Kind(
                    TextDocumentSyncKind::INCREMENTAL,
                )),
                document_symbol_provider: Some(OneOf::Left(true)),
                definition_provider: Some(OneOf::Left(true)),
                ..Default::default()
            },
            offset_encoding: None,
        })
    }

    async fn initialized(&self, _: InitializedParams) {
        tracing::info!("abl-lsp initialisé (encodage {:?})", self.encoding());
    }

    async fn shutdown(&self) -> Result<()> {
        Ok(())
    }

    async fn did_open(&self, params: DidOpenTextDocumentParams) {
        let td = params.text_document;
        let doc = Document::new(td.text, self.encoding());
        self.docs.insert(td.uri.clone(), doc);
        self.publish(td.uri, Some(td.version)).await;
    }

    async fn did_change(&self, params: DidChangeTextDocumentParams) {
        let uri = params.text_document.uri;
        if let Some(mut doc) = self.docs.get_mut(&uri) {
            doc.apply_changes(params.content_changes);
        } else {
            return;
        }
        self.publish(uri, Some(params.text_document.version)).await;
    }

    async fn did_close(&self, params: DidCloseTextDocumentParams) {
        let uri = params.text_document.uri;
        self.docs.remove(&uri);
        self.client.publish_diagnostics(uri, Vec::new(), None).await;
    }

    async fn document_symbol(
        &self,
        params: DocumentSymbolParams,
    ) -> Result<Option<DocumentSymbolResponse>> {
        Ok(self
            .docs
            .get(&params.text_document.uri)
            .map(|doc| DocumentSymbolResponse::Nested(symbols::document_symbols(&doc))))
    }

    async fn goto_definition(
        &self,
        params: GotoDefinitionParams,
    ) -> Result<Option<GotoDefinitionResponse>> {
        let tdp = params.text_document_position_params;
        let uri = tdp.text_document.uri;
        let Some(doc) = self.docs.get(&uri) else {
            return Ok(None);
        };
        let offset = doc.offset(tdp.position);
        Ok(definition::find_definition(&doc, offset).map(|def| {
            let range = doc.range_of(definition::name_node(def));
            GotoDefinitionResponse::Scalar(Location::new(uri.clone(), range))
        }))
    }
}
