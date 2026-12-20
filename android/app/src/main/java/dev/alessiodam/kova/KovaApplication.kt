package dev.alessiodam.kova

import android.app.Application
import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import dev.alessiodam.kova.compose.PendingFiles
import dev.alessiodam.kova.core.Client
import dev.alessiodam.kova.core.ClientInterface
import dev.alessiodam.kova.core.Event
import dev.alessiodam.kova.core.EventListener
import dev.alessiodam.kova.core.Folders
import dev.alessiodam.kova.core.IncomingCall
import dev.alessiodam.kova.core.RoomRights
import dev.alessiodam.kova.core.StartException
import dev.alessiodam.kova.core.watchForCrashes
import dev.alessiodam.kova.device.CrashHandler
import dev.alessiodam.kova.device.DeviceEvents
import dev.alessiodam.kova.device.KeystoreSecrets
import dev.alessiodam.kova.device.KovaDevice
import dev.alessiodam.kova.device.Native
import dev.alessiodam.kova.device.allowCrashReports
import dev.alessiodam.kova.device.notifications.INVITES
import dev.alessiodam.kova.device.notifications.MessageNotifications
import dev.alessiodam.kova.device.notifications.Place
import dev.alessiodam.kova.device.notifications.createChannels
import dev.alessiodam.kova.device.reportExits
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.Page
import dev.alessiodam.kova.state.Preferences
import dev.alessiodam.kova.state.allows
import dev.alessiodam.kova.state.openDevices
import dev.alessiodam.kova.state.openWhenJoined
import dev.alessiodam.kova.state.watchNetwork
import dev.alessiodam.kova.theme.Type
import dev.alessiodam.kova.transfers.MY_DEVICES
import dev.alessiodam.kova.transfers.noticesOf
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull

private const val AWAKE_AFTER_LEAVING_MS = 60_000L
private const val LONGEST_LOOK_MS = 18_000L
private const val HANDING_OVER_MS = 500L
private const val TAB_SESSION = "android.support.customtabs.extra.SESSION"
private val OpenSchemes = setOf("https", "http", "mailto")

class KovaApplication : Application(), KovaDevice {
    override val type by lazy { Type(assets) }
    var state by mutableStateOf<AppState?>(null)
        private set
    var startProblem by mutableStateOf<String?>(null)
        private set
    override lateinit var preferences: Preferences
        private set
    private val scope = MainScope()
    private var sleeping: Job? = null
    private val ready = CompletableDeferred<AppState>()
    @Volatile
    private var visible = false
    private val incoming = MutableStateFlow<IncomingCall?>(null)
    var device by mutableStateOf<DeviceEvents?>(null)
        private set
    override val avatars get() = state?.avatars
    override val incomingCall = incoming.asStateFlow()

    override fun onCreate() {
        super.onCreate()
        preferences = Preferences(this)
        if (!BuildConfig.DEBUG) {
            val before = Thread.getDefaultUncaughtExceptionHandler()
            Thread.setDefaultUncaughtExceptionHandler(CrashHandler(before))
        }
        createChannels(this)
        scope.launch {
            try {
                val client = withContext(Dispatchers.IO) {
                    PendingFiles.clear(this@KovaApplication)
                    openClient().also { if (!visible) it.setAwake(false) }
                }
                val opened = AppState(
                    this@KovaApplication,
                    client,
                    scope,
                    type,
                    ::openInBrowser,
                    ::openLogin,
                    ::copy,
                    preferences,
                )
                val events = DeviceEvents(this@KovaApplication, client, scope)
                device = events
                events.ringing.appShown(visible)
                launch { events.incomingCall.collect { incoming.value = it } }
                launch { opened.offers.collect { events.messages.showOffers(opened.noticesOf(it)) } }
                state = opened
                if (!visible) opened.pause()
                ready.complete(opened)
                watchNetwork(this@KovaApplication, client::reconnect)
                withContext(Dispatchers.IO) { reportExits(this@KovaApplication, preferences) }
                opened.applyCrashReports()
            } catch (problem: StartException.Failed) {
                startProblem = problem.reason
            }
        }
    }

    override fun withClient(act: (ClientInterface) -> Unit) = whenReady { act(it.client) }

    override fun mute(on: Boolean) = whenReady { it.call.mute(on) }

    override fun startScreen() {
        device?.calls?.startScreen()
    }

    override suspend fun pushed(roomId: String, eventId: String) {
        if (visible) return
        val settled = withTimeoutOrNull(LONGEST_LOOK_MS) {
            ready.await().client.pushed(roomId, eventId)
        }
        if (settled == true) {
            delay(HANDING_OVER_MS)
        } else if (state?.preferences?.now?.notifications != false) {
            MessageNotifications(this).unknown()
        }
    }

    override fun pushRenewed(token: String) = whenReady { it.push.renewed(token) }

    fun openRoom(place: Place) = whenReady { opened ->
        opened.page = null
        when (place.roomId) {
            MY_DEVICES -> opened.openDevices()
            INVITES -> opened.page = Page.Invites
            else -> opened.openWhenJoined(place.roomId)
        }
        device?.messages?.clear(place)
    }

    fun shown() {
        visible = true
        device?.ringing?.appShown(true)
        sleeping?.cancel()
        sleeping = null
        whenReady { opened ->
            opened.client.setAwake(true)
            opened.resume()
            opened.newVersion.check()
            device?.messages?.clearUnknown()
        }
    }

    fun hidden() {
        visible = false
        device?.ringing?.appShown(false)
        state?.pause()
        sleeping = scope.launch {
            delay(AWAKE_AFTER_LEAVING_MS)
            val opened = ready.await()
            snapshotFlow { opened.transfers.working }.first { !it }
            opened.client.setAwake(false)
        }
    }

    fun browserReturned(url: String) = whenReady { opened ->
        if (!opened.client.browserReturned(url)) {
            opened.toasts.error("That login is not waiting any more. Start it again.")
        }
    }

    private fun whenReady(act: (AppState) -> Unit) {
        scope.launch { act(ready.await()) }
    }

    private fun openClient(): Client {
        Native.start(this)
        watchForCrashes()
        allowCrashReports(preferences.crashReports)
        val folders = Folders(filesDir.path, cacheDir.path)
        return Client.open(folders, KeystoreSecrets(this), object : EventListener {
            override fun onEvents(events: List<Event>) = deliver(events)
        })
    }

    private fun deliver(events: List<Event>) {
        val known = state
        val rest = if (known == null) events else events.filterNot(known.events::inOrder)
        if (rest.isNotEmpty()) {
            scope.launch {
                val opened = ready.await()
                rest.forEach { event ->
                    if (!opened.events.inOrder(event)) {
                        opened.events.handle(event)
                        if (opened.mayNotify(event)) {
                            device?.handle(
                                event,
                                { opened.rooms.room(it)?.name },
                                opened.people::name,
                                opened.preferences.now.roundAvatars,
                            ) { opened.rooms.rights(it).allows(RoomRights::sendMessages) }
                        }
                    }
                }
            }
        }
    }

    fun answerCrashReports(share: Boolean) {
        preferences.shareCrashReports(share)
        whenReady { it.applyCrashReports() }
    }

    fun openInBrowser(url: String) = openAddress(url) {}

    private fun openLogin(url: String) = openAddress(url) {
        putExtras(Bundle().apply { putBinder(TAB_SESSION, null) })
    }

    private fun copy(text: String) = getSystemService(ClipboardManager::class.java)
        .setPrimaryClip(ClipData.newPlainText(getString(R.string.app_name), text))

    private fun openAddress(url: String, prepare: Intent.() -> Unit) {
        val address = Uri.parse(url)
        if (address.scheme?.lowercase() !in OpenSchemes) {
            state?.toasts?.error("Kova doesn't open this kind of link.")
            return
        }
        val intent = Intent(Intent.ACTION_VIEW, address)
            .addCategory(Intent.CATEGORY_BROWSABLE)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            .apply(prepare)
        try {
            startActivity(intent)
        } catch (_: ActivityNotFoundException) {
            state?.toasts?.error("There is no app on this phone that opens this link.")
        }
    }
}
