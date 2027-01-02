package app.lumen.remote

/**
 * Qualidade "Auto": ajusta a taxa da câmera conforme a rede, sem mudar o tamanho da imagem (trocar a
 * resolução reabre a câmera e pisca no telão). A cada segundo recebe quantos quadros saíram e
 * quantos foram pulados porque a rede não tinha levado os anteriores.
 */
internal class AutoRate {
    private var level = START
    private var bad = 0
    private var good = 0
    /** Segundos bons antes de tentar subir; dobra quando subir não deu certo. */
    private var patience = PATIENCE
    private var sinceUp = Int.MAX_VALUE

    val bitrate get() = LADDER[level]
    val fps get() = if (level < 2) 24 else 30
    val atBottom get() = level == 0

    /** `true`: a rede não deu conta neste segundo. */
    fun second(sent: Int, skipped: Int): Boolean {
        val weak = skipped > 0 && skipped * 5 >= sent + skipped
        if (sinceUp < Int.MAX_VALUE) sinceUp++
        if (weak) {
            good = 0
            if (++bad >= 2) {
                bad = 0
                // Caiu logo depois de subir: espera mais antes de tentar de novo.
                if (sinceUp <= 10) patience = minOf(patience * 2, 120)
                sinceUp = Int.MAX_VALUE
                if (level > 0) level--
            }
        } else {
            bad = 0
            if (skipped == 0 && ++good >= patience && level < LADDER.lastIndex) {
                good = 0
                sinceUp = 0
                level++
            }
        }
        return weak
    }

    private companion object {
        val LADDER = intArrayOf(1_000_000, 1_500_000, 2_500_000, 4_000_000, 6_000_000)
        const val START = 3
        const val PATIENCE = 8
    }
}
