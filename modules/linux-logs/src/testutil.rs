//! A scripted executor for tests.
use async_trait::async_trait;
use ossiframe_core::{
    CancelToken, CommandSpec, ExecError, ExecResult, Executor, ExitStatus, Privilege,
};
use std::sync::Mutex;

pub struct Script {
    replies: Mutex<Vec<ExecResult>>,
    seen: Mutex<Vec<(String, Vec<String>, Privilege)>>,
}

impl Script {
    pub fn new(mut replies: Vec<ExecResult>) -> Self {
        replies.reverse();
        Self {
            replies: Mutex::new(replies),
            seen: Mutex::new(Vec::new()),
        }
    }
    pub fn ok(stdout: &str) -> ExecResult {
        ExecResult {
            exit: ExitStatus::Code(0),
            stdout: stdout.into(),
            stderr: String::new(),
            truncated: false,
        }
    }
    pub fn fail(code: i32, stderr: &str) -> ExecResult {
        ExecResult {
            exit: ExitStatus::Code(code),
            stdout: String::new(),
            stderr: stderr.into(),
            truncated: false,
        }
    }
    pub fn seen(&self) -> Vec<(String, Vec<String>, Privilege)> {
        self.seen.lock().unwrap().clone()
    }
    pub fn all_user(&self) -> bool {
        self.seen().iter().all(|c| matches!(c.2, Privilege::User))
    }
}

#[async_trait]
impl Executor for Script {
    async fn run(&self, spec: &CommandSpec, _: &CancelToken) -> Result<ExecResult, ExecError> {
        assert!(
            self.seen.lock().unwrap().len() < 8,
            "unexpected extra command"
        );
        self.seen.lock().unwrap().push((
            spec.program().to_owned(),
            spec.args().to_vec(),
            spec.privilege(),
        ));
        self.replies
            .lock()
            .unwrap()
            .pop()
            .ok_or_else(|| ExecError::Channel("no scripted reply".into()))
    }
}
