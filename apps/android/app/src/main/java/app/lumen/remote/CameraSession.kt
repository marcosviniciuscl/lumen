package app.lumen.remote

import android.app.ActivityManager
import android.app.KeyguardManager
import android.app.NotificationManager
import android.app.admin.DevicePolicyManager
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.os.Build
import android.os.PowerManager
import android.view.Surface
import androidx.annotation.OptIn
import androidx.annotation.RequiresApi
import androidx.camera.camera2.interop.Camera2Interop
import androidx.camera.camera2.interop.ExperimentalCamera2Interop
import androidx.camera.core.Camera
import androidx.camera.core.CameraSelector
import androidx.camera.core.FocusMeteringAction
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.Preview
import androidx.camera.core.SurfaceOrientedMeteringPointFactory
import androidx.camera.core.resolutionselector.ResolutionSelector
import androidx.camera.core.resolutionselector.ResolutionStrategy
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.view.PreviewView
import androidx.core.content.ContextCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.LifecycleRegistry
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.addJsonObject
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.floatOrNull
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import java.util.concurrent.Executors

/** Por que a tela não pôde ser bloqueada. */
internal enum class LockProblem(val wire: String) {
    None(""),
    /** Falta autorizar o app a bloquear a tela. */
    Permission("permission"),
    /** Este aparelho corta a câmera com a tela apagada. */
    Camera("camera"),
}

/** Como a câmera e o aparelho estão agora. */
internal data class CameraUi(
    val lenses: List<Lens> = emptyList(),
    val lensId: String = "",
    val quality: Quality = Quality.Auto,
    val rotation: Int = Surface.ROTATION_90,
    val fpsLimit: Int = 0,
    val paused: Boolean = false,
    /** Tela apagada (bloqueada) ou escurecida. */
    val dark: Boolean = false,
    val screenLocked: Boolean = false,
    val lockProblem: LockProblem = LockProblem.None,
    val quiet: Boolean = false,
    val quietProblem: Boolean = false,
    val torch: Boolean = false,
    val focusLocked: Boolean = false,
    val zoom: Float = 1f,
    val zoomMin: Float = 1f,
    val zoomMax: Float = 1f,
    val hasTorch: Boolean = false,
    val exposure: Int = 0,
    val exposureMin: Int = 0,
    val exposureMax: Int = 0,
    val white: String = "auto",
) {
    /** Outra câmera começa sem nada ligado. */
    fun fresh() = copy(torch = false, focusLocked = false, zoom = 1f, exposure = 0, white = "auto")
}

/**
 * A câmera enquanto o modo câmera está aberto. Fica fora da tela do app porque tem de continuar
 * com a tela apagada: aí o Android para de redesenhar, mas a câmera, o envio e as ordens do
 * computador seguem aqui ([FilmingService] mantém o app vivo). Tudo na thread principal.
 */
internal class CameraSession(context: Context, private val client: LumenClient, private val camId: String) : LifecycleOwner {
    private val context = context.applicationContext
    private val registry = LifecycleRegistry(this)
    override val lifecycle: Lifecycle get() = registry
    val stream = CameraStream(this.context, client, camId, Build.MODEL ?: "Celular")

    private val _ui = MutableStateFlow(CameraUi())
    val ui: StateFlow<CameraUi> = _ui.asStateFlow()

    /** Fixar o app na tela é coisa da atividade: a tela do app registra aqui. */
    var pin: ((Boolean) -> Unit)? = null

    private val scope = MainScope()
    private val executor = Executors.newSingleThreadExecutor()
    private var provider: ProcessCameraProvider? = null
    private var camera: Camera? = null
    private var analysis: ImageAnalysis? = null
    private var preview: Preview? = null
    private var view: PreviewView? = null
    private var shown = true
    private var lockedAt = 0L
    /** A câmera já foi cortada uma vez: não bloqueia de novo nesta filmagem. */
    private var lockCuts = false
    private var filterBefore = NotificationManager.INTERRUPTION_FILTER_ALL

    private val power = this.context.getSystemService(Context.POWER_SERVICE) as PowerManager
    private val keyguard = this.context.getSystemService(Context.KEYGUARD_SERVICE) as KeyguardManager
    private val notifications = this.context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
    private val policy = this.context.getSystemService(Context.DEVICE_POLICY_SERVICE) as DevicePolicyManager
    private val admin = ComponentName(this.context, ScreenAdmin::class.java)

    fun start(quality: Quality, rotation: Int) {
        _ui.value = _ui.value.copy(quality = quality, rotation = rotation)
        registry.currentState = Lifecycle.State.RESUMED
        FilmingService.start(context)
        stream.quality = quality
        stream.start()
        val future = ProcessCameraProvider.getInstance(context)
        future.addListener({
            if (registry.currentState == Lifecycle.State.DESTROYED) return@addListener
            provider = future.get()
            bind()
        }, ContextCompat.getMainExecutor(context))
        scope.launch { stream.orders.collect { obey(it) } }
        scope.launch {
            var turn = 0
            while (true) {
                delay(1000)
                watchLock()
                if (++turn % 2 == 0) report()
            }
        }
    }

    fun stop() {
        setQuiet(false)
        scope.cancel()
        stream.stop()
        provider?.unbindAll()
        registry.currentState = Lifecycle.State.DESTROYED
        executor.shutdown()
        FilmingService.stop(context)
    }

    /** A tela do app apareceu com a prévia. */
    fun attach(preview: PreviewView) {
        if (view === preview) return
        view = preview
        bind()
    }

    /** A atividade sumiu: com a tela apagada a câmera segue; ao trocar de app, ela para. */
    fun hidden() {
        shown = false
        if (power.isInteractive && !keyguard.isKeyguardLocked) {
            registry.currentState = Lifecycle.State.CREATED
        } else {
            // Sem onde desenhar a prévia: fica só o envio.
            preview?.let { provider?.unbind(it) }
            preview = null
            apply()
        }
    }

    fun shown() {
        if (shown) return
        shown = true
        registry.currentState = Lifecycle.State.RESUMED
        val ui = _ui.value
        // Quem desbloqueou quer a tela normal. Se foi a câmera que caiu, segue só no brilho.
        if (ui.screenLocked) _ui.value = ui.copy(screenLocked = false, dark = ui.lockProblem == LockProblem.Camera)
        bind()
    }

    /** Uma mudança feita aqui ou pedida pelo computador. */
    fun change(edit: (CameraUi) -> CameraUi) {
        val old = _ui.value
        var new = edit(old)
        val other = new.lensId != old.lensId || new.quality != old.quality
        if (other) new = new.fresh()
        _ui.value = new
        stream.quality = new.quality
        stream.fpsLimit = new.fpsLimit
        stream.paused = new.paused
        if (other || new.rotation != old.rotation) bind() else apply()
    }

    fun nextLens() = change { ui ->
        val i = ui.lenses.indexOfFirst { it.id == ui.lensId }
        if (ui.lenses.size > 1) ui.copy(lensId = ui.lenses[(i + 1) % ui.lenses.size].id) else ui
    }

    @OptIn(ExperimentalCamera2Interop::class)
    private fun bind() {
        val p = provider ?: return
        var ui = _ui.value
        val lenses = lenses(context, p)
        val lens = lenses.firstOrNull { it.id == ui.lensId } ?: lenses.firstOrNull()
        val selector = ResolutionSelector.Builder()
            .setResolutionStrategy(ResolutionStrategy(ui.quality.size, ResolutionStrategy.FALLBACK_RULE_CLOSEST_LOWER_THEN_HIGHER))
            .build()
        val viewBuilder = Preview.Builder().setTargetRotation(ui.rotation)
        val analysisBuilder = ImageAnalysis.Builder()
            .setResolutionSelector(selector)
            .setTargetRotation(ui.rotation)
            .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
            .setOutputImageFormat(ImageAnalysis.OUTPUT_IMAGE_FORMAT_YUV_420_888)
        if (lens?.physical != null && Build.VERSION.SDK_INT >= 28) usePhysical(viewBuilder, analysisBuilder, lens.physical)
        val surface = view?.takeIf { shown }
        val newPreview = surface?.let { s -> viewBuilder.build().also { it.setSurfaceProvider(s.surfaceProvider) } }
        val newAnalysis = analysisBuilder.build().also { it.setAnalyzer(executor, stream) }
        runCatching {
            p.unbindAll()
            val cases = listOfNotNull(newPreview, newAnalysis).toTypedArray()
            camera = p.bindToLifecycle(this, lens?.selector() ?: CameraSelector.DEFAULT_BACK_CAMERA, *cases)
            preview = newPreview
            analysis = newAnalysis
        }.onFailure {
            client.reportError("Não consegui abrir a câmera: ${it.message}")
            // Volta à principal.
            if (ui.lensId.isNotEmpty() && ui.lensId != lenses.firstOrNull()?.id) change { c -> c.copy(lensId = "") }
            return
        }
        val cam = camera ?: return
        val zoom = cam.zoomRange()
        val exposure = cam.cameraInfo.exposureState
        ui = ui.copy(
            lenses = lenses,
            lensId = lens?.id ?: "",
            zoomMin = zoom.start,
            zoomMax = zoom.endInclusive,
            hasTorch = cam.cameraInfo.hasFlashUnit(),
            exposureMin = if (exposure.isExposureCompensationSupported) exposure.exposureCompensationRange.lower else 0,
            exposureMax = if (exposure.isExposureCompensationSupported) exposure.exposureCompensationRange.upper else 0,
        )
        _ui.value = ui
        apply()
    }

    /** Leva à câmera o que está escolhido. */
    private fun apply() {
        val cam = camera ?: return
        val ui = _ui.value
        cam.cameraControl.enableTorch(ui.torch)
        cam.cameraControl.setZoomRatio(ui.zoom.coerceIn(ui.zoomMin, maxOf(ui.zoomMin, ui.zoomMax)))
        if (ui.exposureMax > ui.exposureMin) {
            cam.cameraControl.setExposureCompensationIndex(ui.exposure.coerceIn(ui.exposureMin, ui.exposureMax))
        }
        lockPicture(cam, ui.focusLocked, ui.white)
    }

    private fun focus(x: Float, y: Float) {
        val cam = camera ?: return
        val use = analysis ?: return
        val (sx, sy) = sensorPoint(x.coerceIn(0f, 1f), y.coerceIn(0f, 1f), stream.rotation)
        val point = SurfaceOrientedMeteringPointFactory(1f, 1f, use).createPoint(sx, sy)
        runCatching { cam.cameraControl.startFocusAndMetering(FocusMeteringAction.Builder(point).build()) }
    }

    private fun obey(order: JsonObject) {
        fun bool(k: String) = order[k]?.jsonPrimitive?.booleanOrNull
        fun int(k: String) = order[k]?.jsonPrimitive?.intOrNull
        fun text(k: String) = order[k]?.jsonPrimitive?.contentOrNull
        change { ui ->
            ui.copy(
                lensId = text("lens")?.takeIf { id -> ui.lenses.any { it.id == id } } ?: ui.lensId,
                zoom = order["zoom"]?.jsonPrimitive?.floatOrNull ?: ui.zoom,
                torch = bool("torch") ?: ui.torch,
                focusLocked = bool("focus_lock") ?: ui.focusLocked,
                exposure = int("exposure") ?: ui.exposure,
                white = text("white") ?: ui.white,
                quality = text("quality")?.let { name -> Quality.entries.firstOrNull { it.name.lowercase() == name } } ?: ui.quality,
                fpsLimit = int("fps_limit")?.coerceIn(0, 60) ?: ui.fpsLimit,
                paused = bool("paused") ?: ui.paused,
            )
        }
        bool("dark")?.let { setDark(it, bool("lock") == true) }
        bool("quiet")?.let { setQuiet(it) }
        bool("pin")?.let { pin?.invoke(it) }
        (order["focus"] as? JsonArray)?.let { at ->
            val x = at.getOrNull(0)?.jsonPrimitive?.floatOrNull
            val y = at.getOrNull(1)?.jsonPrimitive?.floatOrNull
            if (x != null && y != null) focus(x, y)
        }
        report()
    }

    fun canLock() = policy.isAdminActive(admin)

    /** O pedido do Android para o app poder bloquear a tela (só isso). */
    fun lockPermission(): Intent = Intent(DevicePolicyManager.ACTION_ADD_DEVICE_ADMIN)
        .putExtra(DevicePolicyManager.EXTRA_DEVICE_ADMIN, admin)
        .putExtra(DevicePolicyManager.EXTRA_ADD_EXPLANATION, "Para o computador apagar a tela deste celular enquanto ele filma.")

    /** Apaga a tela ([lock]: bloqueando) ou só escurece; [dark] falso volta ao normal. */
    fun setDark(dark: Boolean, lock: Boolean = false) {
        if (!dark) {
            // Não dá para desbloquear de longe: só acende, e a senha é com quem está com o celular.
            if (_ui.value.screenLocked) wake()
            _ui.value = _ui.value.copy(dark = false, lockProblem = LockProblem.None)
            return
        }
        val problem = when {
            !lock -> LockProblem.None
            lockCuts -> LockProblem.Camera
            !canLock() -> LockProblem.Permission
            else -> LockProblem.None
        }
        var locked = false
        if (lock && problem == LockProblem.None) {
            locked = runCatching { policy.lockNow() }.isSuccess
            lockedAt = System.currentTimeMillis()
        }
        _ui.value = _ui.value.copy(dark = true, screenLocked = locked || _ui.value.screenLocked, lockProblem = problem)
    }

    /** Autorizou depois do pedido: bloqueia agora. */
    fun permissionGiven() {
        val ui = _ui.value
        if (ui.dark && ui.lockProblem == LockProblem.Permission && canLock()) setDark(true, lock = true)
    }

    /** Com a tela bloqueada, confere se a câmera continua: há aparelhos que a cortam. */
    private fun watchLock() {
        val ui = _ui.value
        if (!ui.screenLocked || ui.paused || ui.lockProblem == LockProblem.Camera) return
        val now = System.currentTimeMillis()
        if (now - lockedAt < 8000 || now - stream.lastFrame < 6000) return
        lockCuts = true
        _ui.value = ui.copy(lockProblem = LockProblem.Camera)
        wake()
    }

    @Suppress("DEPRECATION")
    private fun wake() {
        val flags = PowerManager.SCREEN_BRIGHT_WAKE_LOCK or PowerManager.ACQUIRE_CAUSES_WAKEUP
        runCatching { power.newWakeLock(flags, "lumen:acende").acquire(3000) }
    }

    /** "Não perturbar" enquanto filma: ligações e avisos não atrapalham; alarmes tocam. */
    fun setQuiet(on: Boolean) {
        val ui = _ui.value
        if (on == ui.quiet && !ui.quietProblem) return
        if (on && !notifications.isNotificationPolicyAccessGranted) {
            _ui.value = ui.copy(quietProblem = true)
            return
        }
        if (notifications.isNotificationPolicyAccessGranted) {
            runCatching {
                if (on) {
                    filterBefore = notifications.currentInterruptionFilter
                    notifications.setInterruptionFilter(NotificationManager.INTERRUPTION_FILTER_ALARMS)
                } else if (ui.quiet) {
                    notifications.setInterruptionFilter(filterBefore)
                }
            }
        }
        _ui.value = ui.copy(quiet = on, quietProblem = false)
    }

    private fun pinned(): Boolean {
        val manager = context.getSystemService(Context.ACTIVITY_SERVICE) as ActivityManager
        return manager.lockTaskModeState != ActivityManager.LOCK_TASK_MODE_NONE
    }

    /** Conta ao computador como está; ele mostra no painel do celular. */
    private fun report() {
        val ui = _ui.value
        val health = phoneHealth(context)
        stream.report(
            buildJsonObject {
                putJsonArray("lenses") {
                    ui.lenses.forEach { l -> addJsonObject { put("id", l.id); put("label", l.label) } }
                }
                put("lens", ui.lensId)
                put("zoom", ui.zoom)
                put("zoom_min", ui.zoomMin)
                put("zoom_max", ui.zoomMax)
                put("has_torch", ui.hasTorch)
                put("torch", ui.torch)
                put("focus_locked", ui.focusLocked)
                put("exposure", ui.exposure)
                put("exposure_min", ui.exposureMin)
                put("exposure_max", ui.exposureMax)
                put("white", ui.white)
                put("quality", ui.quality.name.lowercase())
                put("fps_limit", ui.fpsLimit)
                put("fps", stream.fps.value)
                put("kbps", stream.kbps)
                put("weak", stream.weak.value != CameraStream.Weak.No)
                health.battery?.let { put("battery", it) }
                put("charging", health.charging)
                health.temp?.let { put("temp", it) }
                health.signal?.let { put("signal", it) }
                put("path", stream.path)
                put("paused", ui.paused)
                put("dark", ui.dark)
                put("screen_locked", ui.screenLocked)
                put("lock_problem", ui.lockProblem.wire)
                put("pinned", pinned())
                put("quiet", ui.quiet)
                put("quiet_problem", ui.quietProblem)
            },
        )
    }
}

@OptIn(ExperimentalCamera2Interop::class)
@RequiresApi(28)
private fun usePhysical(view: Preview.Builder, analysis: ImageAnalysis.Builder, id: String) {
    Camera2Interop.Extender(view).setPhysicalCameraId(id)
    Camera2Interop.Extender(analysis).setPhysicalCameraId(id)
}
