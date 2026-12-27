use std::{path::PathBuf, process::Stdio, time::Duration};

use async_trait::async_trait;
use rmcp::{
    RoleClient, ServiceExt,
    model::{CallToolRequestParams, CallToolResult},
    service::RunningService,
    transport::TokioChildProcess,
};
use serde_json::{Map, Value};
use tokio::{process::Command, sync::Mutex, time::timeout};

use crate::domain::{
    error::ModuleError,
    manifest::{ModuleAction, ModuleManifest},
    module::{Module, ModuleInput},
};

/// The first run may download the module's dependencies.
const START_TIMEOUT: Duration = Duration::from_secs(60);
const CALL_TIMEOUT: Duration = Duration::from_secs(120);

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

type McpSession = RunningService<RoleClient, ()>;

/// A module that runs as a separate MCP server process. The process starts on
/// first use and stops when the module is dropped.
pub(crate) struct McpModule {
    manifest: ModuleManifest,
    directory: PathBuf,
    session: Mutex<Option<McpSession>>,
}

impl McpModule {
    pub fn new(manifest: ModuleManifest, directory: PathBuf) -> Self {
        Self {
            manifest,
            directory,
            session: Mutex::new(None),
        }
    }

    fn command(&self) -> Result<Command, ModuleError> {
        let runtime = self
            .manifest
            .runtime
            .as_ref()
            .ok_or_else(|| ModuleError::Launch("the manifest has no [runtime]".into()))?;
        let program = match runtime.command.strip_prefix("./") {
            Some(relative) => self.directory.join(relative),
            None => PathBuf::from(&runtime.command),
        };
        let mut command = Command::new(program);
        command
            .args(&runtime.args)
            .envs(&runtime.env)
            .current_dir(&self.directory)
            .stderr(Stdio::null())
            .kill_on_drop(true);
        // Otherwise a console window would flash for every module.
        #[cfg(windows)]
        command.creation_flags(CREATE_NO_WINDOW);
        Ok(command)
    }

    async fn start(&self) -> Result<McpSession, ModuleError> {
        let transport = TokioChildProcess::new(self.command()?)
            .map_err(|error| ModuleError::Launch(error.to_string()))?;
        timeout(START_TIMEOUT, ().serve(transport))
            .await
            .map_err(|_| ModuleError::Timeout)?
            .map_err(|error| ModuleError::Launch(error.to_string()))
    }

    fn arguments(action: &ModuleAction, input: &ModuleInput) -> Map<String, Value> {
        let mut arguments = match serde_json::to_value(input) {
            Ok(Value::Object(fields)) => fields,
            _ => Map::new(),
        };
        let fixed = action.arguments.iter();
        arguments.extend(fixed.map(|(name, value)| (name.clone(), Value::from(value.as_str()))));
        arguments
    }

    fn text_of(result: &CallToolResult) -> String {
        result
            .content
            .iter()
            .filter_map(|block| block.as_text())
            .map(|block| block.text.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }
}

#[async_trait]
impl Module for McpModule {
    fn manifest(&self) -> &ModuleManifest {
        &self.manifest
    }

    async fn run(&self, action: &ModuleAction, input: ModuleInput) -> Result<String, ModuleError> {
        let mut slot = self.session.lock().await;
        let session = match slot.take() {
            Some(session) if !session.is_closed() => session,
            _ => self.start().await?,
        };
        let tool = action.tool.clone().unwrap_or_else(|| action.id.clone());
        let request =
            CallToolRequestParams::new(tool).with_arguments(Self::arguments(action, &input));
        // On any error the session is dropped and the next run starts afresh.
        let result = timeout(CALL_TIMEOUT, session.call_tool(request))
            .await
            .map_err(|_| ModuleError::Timeout)?
            .map_err(|error| ModuleError::Failed(error.to_string()))?;
        *slot = Some(session);

        let text = Self::text_of(&result);
        if result.is_error == Some(true) {
            Err(ModuleError::Failed(text))
        } else {
            Ok(text)
        }
    }
}
