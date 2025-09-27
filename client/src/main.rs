/// Cliente Iced para o RPG Dungeon
use dungeon_lib::{
    ClientMessage, Direction, DungeonMap, Player, ServerMessage, CellType, PlayerState
};
use iced::{
    widget::{button, column, container, row, scrollable, text, text_input, Column, Row},
    Element, Task,
};
use serde::{Deserialize, Serialize};

const SERVER_URL: &str = "http://127.0.0.1:3000";

fn main() -> iced::Result {
    env_logger::init();
    iced::application("🏰 Dungeon RPG Client", update, view)
        .run_with(|| (DungeonClient::default(), Task::none()))
}

/// Estado principal do cliente
#[derive(Debug, Clone, Default)]
struct DungeonClient {
    // Estado da conexão
    session_id: Option<String>,
    player_name: String,
    input_text: String,
    
    // Estado do jogo
    player: Option<Player>,
    map: Option<DungeonMap>,
    game_log: Vec<String>,
    
    // Estado da UI
    is_connecting: bool,
    error_message: Option<String>,
}

/// Mensagens da aplicação
#[derive(Debug, Clone)]
enum Message {
    // Eventos de conexão
    InputChanged(String),
    Connect,
    Connected(Result<(String, ServerMessage), String>),
    
    // Eventos de movimento
    Move(Direction),
    
    // Eventos de combate
    Attack,
    UseItem(usize),
    
    // Respostas do servidor
    ServerResponse(Result<ServerMessage, String>),
    
    // UI
    ClearError,
}

/// Request para criar sessão
#[derive(Serialize)]
struct CreateSessionRequest {
    player_name: String,
}

/// Response da criação de sessão
#[derive(Deserialize)]
struct CreateSessionResponse {
    session_id: String,
    message: ServerMessage,
}

/// Request de ação
#[derive(Serialize)]
struct ActionRequest {
    action: ClientMessage,
}

/// Função de atualização do estado
fn update(state: &mut DungeonClient, message: Message) -> Task<Message> {
    match message {
        Message::InputChanged(value) => {
            state.input_text = value;
            Task::none()
        }
        
        Message::Connect => {
            if state.input_text.is_empty() {
                state.error_message = Some("Digite seu nome!".to_string());
                return Task::none();
            }
            
            state.player_name = state.input_text.clone();
            state.is_connecting = true;
            state.error_message = None;
            
            let player_name = state.player_name.clone();
            Task::perform(
                create_session(player_name),
                Message::Connected,
            )
        }
        
        Message::Connected(result) => {
            state.is_connecting = false;
            
            match result {
                Ok((session_id, msg)) => {
                    state.session_id = Some(session_id);
                    process_server_message(state, msg);
                }
                Err(err) => {
                    state.error_message = Some(err);
                }
            }
            Task::none()
        }
        
        Message::Move(direction) => {
            if let Some(session_id) = &state.session_id {
                let action = ClientMessage::Move { direction };
                let session_id = session_id.clone();
                Task::perform(
                    send_action(session_id, action),
                    Message::ServerResponse,
                )
            } else {
                Task::none()
            }
        }
        
        Message::Attack => {
            if let Some(session_id) = &state.session_id {
                let action = ClientMessage::Attack {
                    target_id: "current".to_string(),
                };
                let session_id = session_id.clone();
                Task::perform(
                    send_action(session_id, action),
                    Message::ServerResponse,
                )
            } else {
                Task::none()
            }
        }
        
        Message::UseItem(index) => {
            if let Some(session_id) = &state.session_id {
                let action = ClientMessage::UseItem { item_index: index };
                let session_id = session_id.clone();
                Task::perform(
                    send_action(session_id, action),
                    Message::ServerResponse,
                )
            } else {
                Task::none()
            }
        }
        
        Message::ServerResponse(result) => {
            match result {
                Ok(msg) => {
                    process_server_message(state, msg);
                }
                Err(err) => {
                    state.error_message = Some(err);
                }
            }
            Task::none()
        }
        
        Message::ClearError => {
            state.error_message = None;
            Task::none()
        }
    }
}

/// Função de visualização
fn view(state: &DungeonClient) -> Element<'_, Message> {
    if state.session_id.is_none() {
        // Tela de login
        view_login(state)
    } else {
        // Tela do jogo
        view_game(state)
    }
}

/// Processa mensagem do servidor
fn process_server_message(state: &mut DungeonClient, msg: ServerMessage) {
    match msg {
        ServerMessage::Welcome { player_id: _, map } => {
            state.map = Some(map);
            state.game_log.push("🎮 Conectado ao servidor!".to_string());
        }
        
        ServerMessage::StateUpdate { player, map } => {
            state.player = Some(player);
            state.map = Some(map);
        }
        
        ServerMessage::CombatResult {
            damage_dealt,
            damage_taken,
            enemy_health,
        } => {
            state.game_log.push(format!(
                "⚔️ Você causou {} de dano | Recebeu {} de dano | Vida do inimigo: {}",
                damage_dealt, damage_taken, enemy_health
            ));
        }
        
        ServerMessage::ItemFound { item } => {
            state.game_log.push(format!("📦 Item encontrado: {:?}", item));
        }
        
        ServerMessage::GameOver { victory, message } => {
            state.game_log.push(message);
            if victory {
                state.game_log.push("🎉 VITÓRIA!".to_string());
            } else {
                state.game_log.push("☠️ GAME OVER".to_string());
            }
        }
        
        ServerMessage::Error { message } => {
            state.error_message = Some(message);
        }
        
        ServerMessage::Log { message } => {
            state.game_log.push(message);
        }
    }
}

/// View da tela de login
fn view_login(state: &DungeonClient) -> Element<'_, Message> {
    let title = text("🏰 Dungeon RPG").size(40);
    
    let name_input = text_input("Digite seu nome...", &state.input_text)
        .on_input(Message::InputChanged)
        .on_submit(Message::Connect)
        .padding(10);
    
    let connect_button = button(text("Entrar na Dungeon"))
        .on_press(Message::Connect)
        .padding(10);
    
    let mut content = column![title, name_input, connect_button]
        .spacing(20)
        .align_x(iced::Alignment::Center);
    
    if let Some(err) = &state.error_message {
        content = content.push(text(format!("❌ {}", err)).size(14));
    }
    
    container(content)
        .width(iced::Fill)
        .height(iced::Fill)
        .center_x(iced::Fill)
        .center_y(iced::Fill)
        .into()
}

/// View da tela do jogo
fn view_game(state: &DungeonClient) -> Element<'_, Message> {
    let header = view_header(state);
    let main_area = row![
        view_map(state),
        view_sidebar(state),
    ]
    .spacing(20);
    
    let game_log = view_game_log(state);
    
    column![header, main_area, game_log]
        .spacing(10)
        .padding(20)
        .into()
}

/// View do cabeçalho com status
fn view_header(state: &DungeonClient) -> Element<'_, Message> {
    if let Some(player) = &state.player {
        let health_bar = format!(
            "❤️ HP: {}/{} | ⚔️ ATK: {} | 🛡️ DEF: {}",
            player.health, player.max_health, player.attack, player.defense
        );
        
        let state_text = match player.state {
            PlayerState::Idle => "🚶 Explorando",
            PlayerState::InCombat => "⚔️ Em Combate!",
            PlayerState::Dead => "☠️ Morto",
            PlayerState::Victory => "🎉 Vitória!",
        };
        
        row![
            text(health_bar).size(20),
            text(state_text).size(20),
        ]
        .spacing(20)
        .into()
    } else {
        text("Carregando...").into()
    }
}

/// View do mapa
fn view_map(state: &DungeonClient) -> Element<'_, Message> {
    if let Some(map) = &state.map {
        let mut grid = Column::new();
        
        for (y, row_cells) in map.cells.iter().enumerate() {
            let mut row = Row::new();
            
            for (x, cell) in row_cells.iter().enumerate() {
                let pos = dungeon_lib::Position { x, y };
                
                // Verifica se o jogador está nesta posição
                let is_player_here = state.player
                    .as_ref()
                    .map(|p| p.position == pos)
                    .unwrap_or(false);
                
                let symbol = if is_player_here {
                    "🤺"
                } else {
                    match cell {
                        CellType::Empty => "　",
                        CellType::Wall => "█",
                        CellType::Door => "🚪",
                        CellType::Chest => "📦",
                        CellType::Monster => "👾",
                        CellType::Exit => "🏁",
                        CellType::Player => "🤺",
                    }
                };
                
                row = row.push(text(symbol).size(25));
            }
            
            grid = grid.push(row);
        }
        
        container(grid)
            .padding(10)
            .into()
    } else {
        text("Mapa carregando...").into()
    }
}

/// View da barra lateral com controles
fn view_sidebar(state: &DungeonClient) -> Element<'_, Message> {
    let movement_controls = view_movement_controls();
    let combat_controls = view_combat_controls(state);
    let inventory = view_inventory(state);
    
    column![
        text("🎮 Controles").size(20),
        movement_controls,
        combat_controls,
        inventory,
    ]
    .spacing(20)
    .width(250)
    .into()
}

/// View dos controles de movimento
fn view_movement_controls() -> Element<'static, Message> {
    let up = button(text("↑"))
        .on_press(Message::Move(Direction::Up))
        .width(50);
    let down = button(text("↓"))
        .on_press(Message::Move(Direction::Down))
        .width(50);
    let left = button(text("←"))
        .on_press(Message::Move(Direction::Left))
        .width(50);
    let right = button(text("→"))
        .on_press(Message::Move(Direction::Right))
        .width(50);
    
    column![
        row![
            container(up).width(50),
        ]
        .spacing(5),
        row![
            left,
            down,
            right,
        ]
        .spacing(5),
    ]
    .spacing(5)
    .align_x(iced::Alignment::Center)
    .into()
}

/// View dos controles de combate
fn view_combat_controls(state: &DungeonClient) -> Element<'_, Message> {
    if let Some(player) = &state.player {
        if player.state == PlayerState::InCombat {
            return column![
                text("⚔️ Combate").size(16),
                button(text("Atacar!"))
                    .on_press(Message::Attack)
                    .padding(10),
            ]
            .spacing(10)
            .into();
        }
    }
    
    column![].into()
}

/// View do inventário
fn view_inventory(state: &DungeonClient) -> Element<'_, Message> {
    if let Some(player) = &state.player {
        let mut inv_column = column![text("🎒 Inventário").size(16)].spacing(5);
        
        for (i, item) in player.inventory.iter().enumerate() {
            let item_text = format!("{:?}", item);
            let use_btn = button(text("Usar"))
                .on_press(Message::UseItem(i))
                .padding(5);
            
            inv_column = inv_column.push(
                row![
                    text(item_text).size(12),
                    use_btn,
                ]
                .spacing(5)
            );
        }
        
        scrollable(inv_column)
            .height(200)
            .into()
    } else {
        column![].into()
    }
}

/// View do log do jogo
fn view_game_log(state: &DungeonClient) -> Element<'_, Message> {
    let mut log_content = Column::new();
    
    for msg in state.game_log.iter().rev().take(5) {
        log_content = log_content.push(text(msg).size(14));
    }
    
    container(
        scrollable(log_content)
            .height(100)
    )
    .padding(10)
    .width(iced::Fill)
    .into()
}

// Funções para comunicação com o servidor
// Nota: Usamos ureq que é síncrono, mas embrulhamos em async para compatibilidade com Task

async fn create_session(player_name: String) -> Result<(String, ServerMessage), String> {
    let url = format!("{}/session", SERVER_URL);
    let request = CreateSessionRequest { player_name };
    
    // ureq é síncrono, mas funciona bem em contexto async
    let response = ureq::post(&url)
        .send_json(&request)
        .map_err(|e| format!("Erro de conexão: {}", e))?;
    
    if response.status() != 200 {
        return Err(format!("Erro do servidor: {}", response.status()));
    }
    
    // Usa into_json() do ureq - não precisa de tipo genérico quando a variável já tem tipo
    let text = response.into_body()
        .read_to_string()
        .map_err(|e| format!("Erro ao ler resposta: {}", e))?;
    
    let resp: CreateSessionResponse = serde_json::from_str(&text)
        .map_err(|e| format!("Erro ao processar JSON: {}", e))?;
    
    Ok((resp.session_id, resp.message))
}

async fn send_action(session_id: String, action: ClientMessage) -> Result<ServerMessage, String> {
    let url = format!("{}/session/{}/action", SERVER_URL, session_id);
    let request = ActionRequest { action };
    
    // ureq é síncrono, mas funciona bem em contexto async
    let response = ureq::post(&url)
        .send_json(&request)
        .map_err(|e| format!("Erro de conexão: {}", e))?;
    
    if response.status() != 200 {
        return Err(format!("Erro do servidor: {}", response.status()));
    }
    
    // Com ureq 3.x, read_to_string() não recebe argumentos
    let text = response.into_body()
        .read_to_string()
        .map_err(|e| format!("Erro ao ler resposta: {}", e))?;
    
    serde_json::from_str(&text)
        .map_err(|e| format!("Erro ao processar JSON: {}", e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_initial_state() {
        let client = DungeonClient::default();
        
        assert!(client.session_id.is_none());
        assert!(client.player.is_none());
        assert!(client.map.is_none());
        assert_eq!(client.game_log.len(), 0);
        assert!(!client.is_connecting);
    }

    #[test]
    fn test_process_welcome_message() {
        let mut client = DungeonClient::default();
        
        let msg = ServerMessage::Welcome {
            player_id: "test123".to_string(),
            map: DungeonMap::new(),
        };
        
        process_server_message(&mut client, msg);
        
        assert!(client.map.is_some());
        assert_eq!(client.game_log.len(), 1);
        assert!(client.game_log[0].contains("Conectado"));
    }

    #[test]
    fn test_process_combat_result() {
        let mut client = DungeonClient::default();
        
        let msg = ServerMessage::CombatResult {
            damage_dealt: 10,
            damage_taken: 5,
            enemy_health: 20,
        };
        
        process_server_message(&mut client, msg);
        
        assert!(client.game_log.last().unwrap().contains("10 de dano"));
    }

    #[test]
    fn test_process_error_message() {
        let mut client = DungeonClient::default();
        
        let msg = ServerMessage::Error {
            message: "Test error".to_string(),
        };
        
        process_server_message(&mut client, msg);
        
        assert_eq!(client.error_message, Some("Test error".to_string()));
    }
}
