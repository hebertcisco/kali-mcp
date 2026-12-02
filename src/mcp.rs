use crate::validation::validate_schema;
use anyhow::Result;
use kali_mcp_core::{ToolContext, ToolRegistry};
use rmcp::{
    model::{
        CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation,
        ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool as McpTool,
    },
    service::{RequestContext, ServiceExt},
    transport::io::stdio,
    ErrorData as McpError, RoleServer, ServerHandler,
};
use serde_json::Value;

pub async fn serve(registry: ToolRegistry, context: ToolContext) -> Result<()> {
    let server = KaliMcpServer { registry, context };
    server.serve(stdio()).await?.waiting().await?;
    Ok(())
}

struct KaliMcpServer {
    registry: ToolRegistry,
    context: ToolContext,
}

impl ServerHandler for KaliMcpServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("kali-mcp", env!("CARGO_PKG_VERSION")))
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, McpError> {
        let tools = self
            .registry
            .schemas()
            .into_iter()
            .map(|schema| to_mcp_tool(schema.name, schema.description, schema.input_schema))
            .collect();
        Ok(ListToolsResult::with_all_items(tools))
    }

    fn get_tool(&self, name: &str) -> Option<McpTool> {
        let schema = self
            .registry
            .schemas()
            .into_iter()
            .find(|tool| tool.name == name)?;
        Some(to_mcp_tool(
            schema.name,
            schema.description,
            schema.input_schema,
        ))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, McpError> {
        let name = request.name.as_ref();
        let arguments = Value::Object(request.arguments.unwrap_or_default());
        let tool = self
            .registry
            .resolve(name)
            .ok_or_else(|| McpError::invalid_params(format!("unknown tool: {name}"), None))?;
        validate_schema(&tool.input_schema(), &arguments)
            .map_err(|error| McpError::invalid_params(error, None))?;
        let output = tool
            .execute(arguments, &self.context)
            .await
            .map_err(|error| McpError::internal_error(error.to_string(), None))?;

        let mut result = CallToolResult::success(vec![ContentBlock::text(output.content)]);
        result.is_error = Some(output.is_error);
        Ok(CallToolResponse::Complete(result))
    }
}

fn to_mcp_tool(name: String, description: String, schema: Value) -> McpTool {
    McpTool::new(
        name,
        description,
        schema.as_object().cloned().unwrap_or_default(),
    )
}
