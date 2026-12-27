//! Em que monitor a janela de um telão nativo está de verdade, e como levá-la ao monitor dela.
//!
//! O projetor que some e volta em menos de um segundo (divisor HDMI religado, cabo mexido) não
//! muda a lista de monitores entre duas conferências do vigia, mas o sistema já levou a janela
//! para a tela do operador e não a devolve.

use winit::monitor::MonitorHandle;
use winit::window::{Fullscreen, Window};

/// Canto e tamanho de um monitor na área de trabalho.
type Area = ((i32, i32), (u32, u32));

/// Em qual das áreas o ponto está.
fn area_at(areas: &[Area], (x, y): (i32, i32)) -> Option<usize> {
    areas.iter().position(|&((ax, ay), (w, h))| x >= ax && y >= ay && x < ax + w as i32 && y < ay + h as i32)
}

/// O monitor onde está o meio da janela. Não usa o que o winit lembra (`current_monitor` pode estar
/// velho): pergunta ao sistema. No Wayland a posição não existe, e aí vale o que ele lembra.
pub fn monitor_of(w: &Window) -> Option<MonitorHandle> {
    let Ok(p) = w.inner_position() else { return w.current_monitor() };
    let z = w.inner_size();
    let mut list: Vec<MonitorHandle> = w.available_monitors().collect();
    let areas: Vec<Area> = list.iter().map(|m| ((m.position().x, m.position().y), (m.size().width, m.size().height))).collect();
    let i = area_at(&areas, (p.x + z.width as i32 / 2, p.y + z.height as i32 / 2))?;
    Some(list.swap_remove(i))
}

/// Põe a janela em tela cheia no monitor. O winit ignora o pedido quando ela já está "em tela cheia
/// neste monitor", mesmo que o sistema a tenha levado para outro: por isso sai da tela cheia antes.
/// `false`: já estava no lugar.
pub fn put_on(w: &Window, m: &MonitorHandle) -> bool {
    let full = Some(Fullscreen::Borderless(Some(m.clone())));
    if w.fullscreen() == full && monitor_of(w).as_ref() == Some(m) {
        return false;
    }
    w.set_fullscreen(None);
    w.set_outer_position(m.position());
    w.set_fullscreen(full);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_middle_of_the_window_tells_the_monitor() {
        let two = [((0, 0), (1920, 1080)), ((1920, 0), (1280, 720))];
        assert_eq!(area_at(&two, (960, 540)), Some(0));
        assert_eq!(area_at(&two, (1920 + 640, 360)), Some(1));
        // Na divisa é o da direita; fora de todos, nenhum.
        assert_eq!(area_at(&two, (1920, 0)), Some(1));
        assert_eq!(area_at(&two, (2000, 900)), None);
        assert_eq!(area_at(&two, (-10, 10)), None);
    }
}
