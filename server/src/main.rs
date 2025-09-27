use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::Json,
    routing::{get, post},
    Router,
};
use dungeon_lib::{
    CombatSystem, DungeonManager, ClientMessage, ServerMessage, Direction
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
use tower_http::cors::CorsLayer;

/// Estado compartilhado do servidor
#[derive(Clone)]
struct AppState {
    sessions: Arc<Mutex<HashMap<String, GameSession>>>,
}

/// Sessão de jogo para cada jogador
struct GameSession {
    manager: DungeonManager,
}

/// Request para criar nova sessão
#[derive(Debug, Deserialize)]
struct CreateSessionRequest {
    player_name: String,
}

/// Response com ID da sessão
#[derive(Debug, Serialize)]
struct CreateSessionResponse {
    session_id: String,
    message: ServerMessage,
}

/// Request para ação do jogador
#[derive(Debug, Deserialize)]
struct ActionRequest {
    action: ClientMessage,
}

impl AppState {
    fn new() -> Self {
        AppState {
            sessions: Arc::new(Mutex::new(HashMap::new())),
        }
    }
}

#[tokio::main]
async fn main() {
    // Inicializa logger
    env_logger::init();
    log::info!("🚀 Iniciando servidor Dungeon RPG...");

    // Cria estado compartilhado
    let state = AppState::new();

    // Define rotas - IMPORTANTE: usar {id} ao invés de :id
    let app = Router::new()
        .route("/", get(health_check))
        .route("/session", post(create_session))
        .route("/session/{id}/action", post(handle_action))
        .route("/session/{id}/status", get(get_status))
        .layer(CorsLayer::permissive())
        .with_state(state);

    // Endereço do servidor
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], 3000));
    log::info!("🎮 Servidor rodando em http://{}", addr);

    // Inicia servidor
    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

/// Health check endpoint
async fn health_check() -> &'static str {
    "🏰 Dungeon RPG Server is running!"
}

/// Cria nova sessão de jogo
async fn create_session(
    State(state): State<AppState>,
    Json(req): Json<CreateSessionRequest>,
) -> Result<Json<CreateSessionResponse>, StatusCode> {
    log::info!("📝 Nova sessão para jogador: {}", req.player_name);

    // Gera um ID único usando timestamp e um contador simples
    use std::time::{SystemTime, UNIX_EPOCH};
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis();
    let session_id = format!("session_{}", timestamp);
    
    let manager = DungeonManager::new(req.player_name.clone());
    
    let welcome_msg = ServerMessage::Welcome {
        player_id: manager.player.id.clone(),
        map: manager.map.clone(),
    };

    let session = GameSession {
        manager,
    };

    // Adiciona sessão ao estado
    state.sessions.lock().unwrap().insert(session_id.clone(), session);

    Ok(Json(CreateSessionResponse {
        session_id,
        message: welcome_msg,
    }))
}

/// Processa ação do jogador
async fn handle_action(
    State(state): State<AppState>,
    Path(session_id): Path<String>,
    Json(req): Json<ActionRequest>,
) -> Result<Json<ServerMessage>, StatusCode> {
    log::info!("⚡ Ação recebida para sessão: {}", session_id);

    let mut sessions = state.sessions.lock().unwrap();
    
    let session = sessions
        .get_mut(&session_id)
        .ok_or(StatusCode::NOT_FOUND)?;

    let response = match req.action {
        ClientMessage::Connect { player_name } => {
            log::warn!("Tentativa de reconexão: {}", player_name);
            ServerMessage::Error {
                message: "Sessão já existe. Use a rota /session para criar nova.".to_string(),
            }
        }
        
        ClientMessage::Move { direction } => {
            handle_movement(&mut session.manager, direction)
        }
        
        ClientMessage::Attack { target_id: _ } => {
            handle_combat(&mut session.manager)
        }
        
        ClientMessage::UseItem { item_index } => {
            handle_item_use(&mut session.manager, item_index)
        }
        
        ClientMessage::Disconnect => {
            log::info!("👋 Jogador desconectando: {}", session_id);
            ServerMessage::Log {
                message: "Até logo, aventureiro!".to_string(),
            }
        }
    };

    Ok(Json(response))
}

/// Obtém status atual da sessão
async fn get_status(
    State(state): State<AppState>,
    Path(session_id): Path<String>,
) -> Result<Json<ServerMessage>, StatusCode> {
    let sessions = state.sessions.lock().unwrap();
    
    let session = sessions
        .get(&session_id)
        .ok_or(StatusCode::NOT_FOUND)?;

    Ok(Json(ServerMessage::StateUpdate {
        player: session.manager.player.clone(),
        map: session.manager.map.clone(),
    }))
}

/// Processa movimento do jogador
fn handle_movement(manager: &mut DungeonManager, direction: Direction) -> ServerMessage {
    match manager.move_player(direction) {
        Ok(event) => {
            log::info!("Movimento processado: {:?}", event);
            
            // Retorna atualização de estado
            ServerMessage::StateUpdate {
                player: manager.player.clone(),
                map: manager.map.clone(),
            }
        }
        Err(msg) => ServerMessage::Error { message: msg },
    }
}

/// Processa combate
fn handle_combat(manager: &mut DungeonManager) -> ServerMessage {
    if let Some(ref mut monster) = manager.current_monster {
        let result = CombatSystem::execute_round(&mut manager.player, monster);
        
        if result.combat_ended {
            manager.end_combat(result.player_won);
            
            if result.player_won {
                ServerMessage::Log {
                    message: "🎉 Vitória! Você derrotou o monstro!".to_string(),
                }
            } else {
                ServerMessage::GameOver {
                    victory: false,
                    message: "☠️ Você foi derrotado...".to_string(),
                }
            }
        } else {
            ServerMessage::CombatResult {
                damage_dealt: result.player_damage,
                damage_taken: result.monster_damage,
                enemy_health: result.monster_health,
            }
        }
    } else {
        ServerMessage::Error {
            message: "Não há monstro para atacar!".to_string(),
        }
    }
}

/// Processa uso de item
fn handle_item_use(manager: &mut DungeonManager, index: usize) -> ServerMessage {
    match manager.use_item(index) {
        Ok(msg) => ServerMessage::Log { message: msg },
        Err(msg) => ServerMessage::Error { message: msg },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::Request;
    use tower::ServiceExt;

    #[tokio::test]
    async fn test_health_check() {
        let state = AppState::new();
        let app = Router::new()
            .route("/", get(health_check))
            .with_state(state);

        let response = app
            .oneshot(Request::builder().uri("/").body(axum::body::Body::empty()).unwrap())
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn test_create_session() {
        let state = AppState::new();
        let app = Router::new()
            .route("/session", post(create_session))
            .with_state(state.clone());

        let body = serde_json::to_string(&CreateSessionRequest {
            player_name: "TestHero".to_string(),
        })
        .unwrap();

        let request = Request::builder()
            .method("POST")
            .uri("/session")
            .header("content-type", "application/json")
            .body(axum::body::Body::from(body))
            .unwrap();

        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);

        // Verifica se a sessão foi criada
        let sessions = state.sessions.lock().unwrap();
        assert_eq!(sessions.len(), 1);
    }

    #[test]
    fn test_handle_movement() {
        let mut manager = DungeonManager::new("TestPlayer".to_string());
        manager.player.position = dungeon_lib::Position { x: 5, y: 5 };
        
        let response = handle_movement(&mut manager, Direction::Right);
        
        match response {
            ServerMessage::StateUpdate { player, .. } => {
                assert_eq!(player.position.x, 6);
            }
            _ => panic!("Expected StateUpdate"),
        }
    }

    #[test]
    fn test_handle_combat_without_monster() {
        let mut manager = DungeonManager::new("TestPlayer".to_string());
        manager.current_monster = None;
        
        let response = handle_combat(&mut manager);
        
        match response {
            ServerMessage::Error { message } => {
                assert!(message.contains("Não há monstro"));
            }
            _ => panic!("Expected Error message"),
        }
    }
}
