/**
 * Pergunta de sim ou não. **Sempre com `await`.** No programa, o plugin de diálogo do Tauri troca
 * `window.confirm` por uma versão que responde depois: sem esperar, a promessa valia como "sim" e o
 * Lumen apagava antes de a pessoa responder. No navegador a resposta é na hora, e o `await` não atrapalha.
 */
export const confirmed = async (message: string): Promise<boolean> => (await window.confirm(message)) === true;
