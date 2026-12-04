use super::*;

#[tokio::test]
async fn test_tasks_send_with_context_id() -> Result<()> {
    let (server, client) = test_server().await?;

    let resp = client
        .post(format!("{}/message:send", server.local_url))
        .json(&json!({
            "message": {"role": "ROLE_USER", "parts": [{"type": "text", "text": "hello"}], "messageId": "msg-hello"},
            "contextId": "ctx-123"
        }))
        .send()
        .await?;

    let body: serde_json::Value = resp.json().await?;
    assert_eq!(
        body["task"]["contextId"], "ctx-123",
        "contextId should be stored"
    );

    server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn test_tasks_send_without_context_id_mints_uuid() -> Result<()> {
    let (server, client) = test_server().await?;

    let resp = client
        .post(format!("{}/message:send", server.local_url))
        .json(&json!({
            "message": {"role": "ROLE_USER", "parts": [{"type": "text", "text": "hello"}], "messageId": "msg-hello"}
        }))
        .send()
        .await?;

    let body: serde_json::Value = resp.json().await?;
    assert!(
        !body["task"]["contextId"].is_null(),
        "contextId must not be null when omitted, got: {body}"
    );
    let context_id = body["task"]["contextId"]
        .as_str()
        .ok_or("contextId should be a string when omitted")?;
    assert!(
        uuid::Uuid::parse_str(context_id).is_ok(),
        "contextId should be a UUID when omitted, got: {context_id}"
    );

    server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn test_send_stream_without_context_id_mints_uuid() -> Result<()> {
    let (server, client) = test_server().await?;

    let resp = client
        .post(format!("{}/message:stream", server.local_url))
        .json(&json!({
            "message": {"role": "ROLE_USER", "parts": [{"type": "text", "text": "stream"}], "messageId": "msg-9"}
        }))
        .send()
        .await?;

    // Wait for the streamed task to become visible via GET /tasks.
    let task_id = wait_for_task_in_state(
        &client,
        &server.local_url,
        "TASK_STATE_WORKING",
        Duration::from_secs(5),
    )
    .await?;

    // Cancel the task to trigger a terminal event and close the SSE stream
    client
        .post(format!("{}/tasks/{}/cancel", server.local_url, task_id))
        .send()
        .await?;

    // Read the SSE body (stream should close after the cancel event)
    let body = tokio::time::timeout(Duration::from_secs(5), resp.bytes())
        .await
        .map_err(|_| "SSE stream should close after cancel")?
        .map_err(|e| format!("SSE body read failed: {e:?}"))?;
    let text = String::from_utf8_lossy(&body);

    let events = sse_data_events(&text);
    let task_event = events
        .iter()
        .find(|e| e.get("task").is_some())
        .ok_or("should have a task event")?;
    assert!(
        !task_event["task"]["contextId"].is_null(),
        "contextId must not be null when omitted, got: {task_event}"
    );
    let context_id = task_event["task"]["contextId"]
        .as_str()
        .ok_or("contextId should be a string when omitted")?;
    assert!(
        uuid::Uuid::parse_str(context_id).is_ok(),
        "contextId should be a UUID when omitted, got: {context_id}"
    );

    server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn test_tasks_send_with_parent_task_id() -> Result<()> {
    let (server, client) = test_server().await?;

    let resp = client
        .post(format!("{}/message:send", server.local_url))
        .json(&json!({
            "message": {"role": "ROLE_USER", "parts": [{"type": "text", "text": "hello"}], "messageId": "msg-hello"},
            "parentTaskId": "parent-456"
        }))
        .send()
        .await?;

    let body: serde_json::Value = resp.json().await?;
    assert_eq!(
        body["task"]["parentTaskId"], "parent-456",
        "parentTaskId should be stored"
    );

    server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn test_tasks_send_with_context_and_parent() -> Result<()> {
    let (server, client) = test_server().await?;

    let resp = client
        .post(format!("{}/message:send", server.local_url))
        .json(&json!({
            "message": {"role": "ROLE_USER", "parts": [{"type": "text", "text": "hello"}], "messageId": "msg-hello"},
            "contextId": "ctx-123",
            "parentTaskId": "parent-456"
        }))
        .send()
        .await?;

    let body: serde_json::Value = resp.json().await?;
    assert_eq!(
        body["task"]["contextId"], "ctx-123",
        "contextId should be stored"
    );
    assert_eq!(
        body["task"]["parentTaskId"], "parent-456",
        "parentTaskId should be stored"
    );

    server.shutdown().await;
    Ok(())
}
