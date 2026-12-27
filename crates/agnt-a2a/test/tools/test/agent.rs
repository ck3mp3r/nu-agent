use super::*;

#[tokio::test]
async fn test_handle_agent_list_empty() -> Result<()> {
    let ctx = A2aToolContext {
        client: A2aClient::new(crate::test_support::test_transport()),
        cache: Arc::new(PeerCache::default()),
        refresher: None,
        own_card: AgentCard::default(),
        task_store: None,
        completion_tx: None,
        runtime_handle: None,
    };
    let result = Tool::AgentList
        .handle(ctx, serde_json::json!({}))
        .await
        .map_err(|e| format!("{e:?}"))?;
    let agents = result["agents"]
        .as_array()
        .ok_or("should have agents array")?;
    assert_eq!(agents.len(), 0);
    Ok(())
}

#[tokio::test]
async fn test_handle_agent_list_with_peers() -> Result<()> {
    let ctx = A2aToolContext {
        cache: Arc::new(PeerCache::default()),
        refresher: None,
        client: A2aClient::new(crate::test_support::test_transport()),
        own_card: AgentCard::default(),
        task_store: None,
        completion_tx: None,
        runtime_handle: None,
    };
    ctx.cache.add_or_update(Peer {
        name: "alice".into(),
        url: "http://127.0.0.1:8080".into(),
        host: "127.0.0.1".into(),
        port: 8080,
        card: Some(AgentCard {
            name: "alice".into(),
            description: Some("Alice agent".into()),
            skills: vec![Skill {
                id: "chat".into(),
                name: "Chat".into(),
                description: "Chatting".into(),
                inputs: None,
                outputs: None,
            }],
            ..Default::default()
        }),
        discovered_at: std::time::Instant::now(),
    });
    let result = Tool::AgentList
        .handle(ctx, serde_json::json!({}))
        .await
        .map_err(|e| format!("{e:?}"))?;
    let agents = result["agents"]
        .as_array()
        .ok_or("should have agents array")?;
    assert_eq!(agents.len(), 1);
    assert_eq!(result["agents"][0]["name"], "alice");
    Ok(())
}

#[tokio::test]
async fn test_handle_agent_get_card_not_found() -> Result<()> {
    let ctx = A2aToolContext {
        cache: Arc::new(PeerCache::default()),
        refresher: None,
        client: A2aClient::new(crate::test_support::test_transport()),
        own_card: AgentCard::default(),
        task_store: None,
        completion_tx: None,
        runtime_handle: None,
    };
    let params = serde_json::json!({"name": "nonexistent"});
    let result = Tool::GetCard.handle(ctx, params).await;
    let err = result
        .err()
        .ok_or("a get-card call for an unknown agent must fail")?;
    assert!(err.contains("not found"));
    Ok(())
}
