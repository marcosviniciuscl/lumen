//! O mouse não entra no monitor onde há telão aberto: a igreja o veria passando pela projeção
//! (Configurações › Geral, "Manter o mouse fora do telão").
//!
//! No Linux com X11 são barreiras do próprio servidor gráfico (XFixes) nos quatro lados do monitor:
//! ninguém entra, e quem já estava lá sai. Elas somem sozinhas se o Lumen fechar ou cair. No Windows
//! e no Wayland não há barreira: o telão em tela cheia só esconde o cursor (`native.rs`).

use std::sync::Mutex;

/// Canto e tamanho de um monitor na área de trabalho.
pub type Area = ((i32, i32), (u32, u32));

/// Para que lado o mouse pode atravessar uma barreira.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pass {
    Left,
    Right,
    Up,
    Down,
}

/// As barreiras em volta de um monitor (x1, y1, x2, y2): só deixam sair.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn walls(((x, y), (w, h)): Area) -> [([i32; 4], Pass); 4] {
    let (r, b) = (x + w as i32, y + h as i32);
    [
        ([x, y, x, b - 1], Pass::Left),
        ([r, y, r, b - 1], Pass::Right),
        ([x, y, r - 1, y], Pass::Up),
        ([x, b, r - 1, b], Pass::Down),
    ]
}

/// O ponto da área mais perto deste.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn nearest(((ax, ay), (w, h)): Area, (x, y): (i32, i32)) -> (i32, i32) {
    (x.clamp(ax, ax + w.max(1) as i32 - 1), y.clamp(ay, ay + h.max(1) as i32 - 1))
}

/// Os monitores cercados agora e a tela do operador, para onde o mouse volta.
#[derive(Default, PartialEq, Eq, Debug)]
struct Fence {
    around: Vec<Area>,
    home: Area,
}

#[derive(Default)]
struct State {
    fence: Fence,
    #[cfg(target_os = "linux")]
    x11: Option<x11::Walls>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

/// Cerca estes monitores (vazio = nenhum). O vigia de monitores chama a cada conferência; repetir
/// os mesmos não faz nada. `home` é a tela do operador.
pub fn fence(mut around: Vec<Area>, home: Area) {
    around.sort_unstable();
    around.dedup();
    let home = if around.is_empty() { Area::default() } else { home };
    let new = Fence { around, home };
    let Ok(mut st) = STATE.lock() else { return };
    let st = st.get_or_insert_default();
    if new == st.fence {
        return;
    }
    tracing::debug!(target: "lumen::telao", "mouse barrado em {:?}", new.around);
    #[cfg(target_os = "linux")]
    {
        // Conexão nova a cada mudança: a antiga, ao fechar, leva as barreiras dela.
        st.x11 = None;
        if !new.around.is_empty() {
            match x11::Walls::build(&new.around) {
                Ok(w) => st.x11 = Some(w),
                Err(e) => tracing::warn!("não deu para manter o mouse fora do telão: {e}"),
            }
        }
    }
    st.fence = new;
}

/// O mouse apareceu num telão: se ali é cercado, volta para a borda da tela do operador. Acontece
/// com o mouse que já estava lá quando o telão abriu e com um defeito do X11: num movimento rápido na
/// diagonal, a poucas linhas do topo ou do pé da tela, a barreira às vezes não pega.
pub fn send_back() {
    #[cfg(target_os = "linux")]
    if let Ok(st) = STATE.lock() {
        if let Some((w, f)) = st.as_ref().and_then(|s| Some((s.x11.as_ref()?, &s.fence))) {
            if let Err(e) = w.send_back(&f.around, f.home) {
                tracing::debug!(target: "lumen::telao", "devolver o mouse: {e}");
            }
        }
    }
}

#[cfg(target_os = "linux")]
mod x11 {
    use x11rb::connection::Connection;
    use x11rb::protocol::xfixes::{BarrierDirections, ConnectionExt as _};
    use x11rb::protocol::xproto::ConnectionExt as _;
    use x11rb::rust_connection::RustConnection;

    use super::{nearest, walls, Area, Pass};

    type Res<T> = Result<T, Box<dyn std::error::Error>>;

    /// As barreiras vivem enquanto esta conexão estiver aberta.
    pub struct Walls {
        conn: RustConnection,
        root: u32,
    }

    impl Walls {
        pub fn build(around: &[Area]) -> Res<Self> {
            let (conn, n) = x11rb::connect(None)?;
            let root = conn.setup().roots[n].root;
            conn.xfixes_query_version(5, 0)?.reply()?;
            let c = |v: i32| u16::try_from(v.max(0)).unwrap_or(u16::MAX);
            for ([x1, y1, x2, y2], pass) in around.iter().flat_map(|a| walls(*a)) {
                let way = match pass {
                    Pass::Left => BarrierDirections::NEGATIVE_X,
                    Pass::Right => BarrierDirections::POSITIVE_X,
                    Pass::Up => BarrierDirections::NEGATIVE_Y,
                    Pass::Down => BarrierDirections::POSITIVE_Y,
                };
                let id = conn.generate_id()?;
                conn.xfixes_create_pointer_barrier(id, root, c(x1), c(y1), c(x2), c(y2), way, &[])?.check()?;
            }
            Ok(Self { conn, root })
        }

        pub fn send_back(&self, around: &[Area], home: Area) -> Res<()> {
            let p = self.conn.query_pointer(self.root)?.reply()?;
            let at = (i32::from(p.root_x), i32::from(p.root_y));
            if around.iter().any(|a| nearest(*a, at) == at) {
                let (x, y) = nearest(home, at);
                self.conn.warp_pointer(0u32, self.root, 0, 0, 0, 0, i16::try_from(x)?, i16::try_from(y)?)?.check()?;
            }
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walls_surround_the_projector_and_only_let_out() {
        let all = walls(((1920, 0), (1280, 720)));
        assert_eq!(all[0], ([1920, 0, 1920, 719], Pass::Left), "na divisa com o notebook só se passa para a esquerda");
        assert_eq!(all[1], ([3200, 0, 3200, 719], Pass::Right));
        assert_eq!(all[2], ([1920, 0, 3199, 0], Pass::Up));
        assert_eq!(all[3], ([1920, 720, 3199, 720], Pass::Down));
    }

    #[test]
    fn mouse_goes_back_to_the_nearest_point_of_the_operator_screen() {
        let home = ((0, 0), (1920, 1080));
        assert_eq!(nearest(home, (1929, 4)), (1919, 4));
        assert_eq!(nearest(home, (3000, 1200)), (1919, 1079));
        assert_eq!(nearest(home, (300, 200)), (300, 200), "já está nela");
        assert_eq!(nearest(((1920, 0), (1280, 720)), (100, 700)), (1920, 700));
    }
}
