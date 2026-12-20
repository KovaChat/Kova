package dev.alessiodam.kova.state

import android.content.Context
import androidx.compose.runtime.Stable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.alessiodam.kova.calls.CallModel
import dev.alessiodam.kova.calls.SoundboardModel
import dev.alessiodam.kova.calls.Volumes
import dev.alessiodam.kova.chat.Clock
import dev.alessiodam.kova.chat.localPart
import dev.alessiodam.kova.compose.UPLOADS
import dev.alessiodam.kova.compose.decide
import dev.alessiodam.kova.core.AuthAnswer
import dev.alessiodam.kova.core.AuthPrompt
import dev.alessiodam.kova.core.ClientInterface
import dev.alessiodam.kova.core.Connection
import dev.alessiodam.kova.core.Event
import dev.alessiodam.kova.core.MediaPreviewSettings
import dev.alessiodam.kova.core.MediaPreviews
import dev.alessiodam.kova.core.MediaRef
import dev.alessiodam.kova.core.NotificationRules
import dev.alessiodam.kova.core.PreviewAnswer
import dev.alessiodam.kova.core.Problem
import dev.alessiodam.kova.core.ProfileCommand
import dev.alessiodam.kova.core.Revision
import dev.alessiodam.kova.core.ServerFeatures
import dev.alessiodam.kova.core.ServerSupport
import dev.alessiodam.kova.core.Transfer
import dev.alessiodam.kova.core.Work
import dev.alessiodam.kova.device.allowCrashReports
import dev.alessiodam.kova.device.calls.MuteSoundPlayer
import dev.alessiodam.kova.device.push.Push
import dev.alessiodam.kova.login.LoginState
import dev.alessiodam.kova.manage.ManageModel
import dev.alessiodam.kova.media.MediaFiles
import dev.alessiodam.kova.packs.PacksModel
import dev.alessiodam.kova.pages.Directory
import dev.alessiodam.kova.pages.InboxModel
import dev.alessiodam.kova.picker.EmojiModel
import dev.alessiodam.kova.picker.GifModel
import dev.alessiodam.kova.settings.SettingsModel
import dev.alessiodam.kova.spaces.Advanced
import dev.alessiodam.kova.theme.Type
import dev.alessiodam.kova.transfers.TransfersModel
import dev.alessiodam.kova.ui.Toasts
import java.time.ZoneId
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

sealed interface Screen {
    data object Starting : Screen
    class Login(val state: LoginState) : Screen
    class Unlock(val refusals: Int) : Screen
    class Chats(val userId: String) : Screen
}

private const val SYNC_TIME_MS = 1500L

private val NoFeatures = ServerFeatures(jumpToDate = false, loginCodes = false, policyServers = false)
private val MediaPreviewDefaults = MediaPreviewSettings(MediaPreviews.EVERYWHERE, true, emptyMap())

@Stable
class AppState(
    internal val context: Context,
    val client: ClientInterface,
    internal val scope: CoroutineScope,
    internal val type: Type,
    internal val openBrowser: (String) -> Unit,
    internal val openLogin: (String) -> Unit,
    val copy: (String) -> Unit,
    val preferences: Preferences,
) {
    val toasts = Toasts()
    var screen by mutableStateOf<Screen>(Screen.Starting)
        internal set
    var auth by mutableStateOf<AuthPrompt?>(null)
        internal set
    var support by mutableStateOf<ServerSupport?>(null)
        internal set
    var working by mutableStateOf<Work?>(null)
        internal set
    var locked by mutableStateOf(false)
        internal set
    var card by mutableStateOf<PreviewAnswer?>(null)
        internal set
    var page by mutableStateOf<Page?>(null)
    var rules by mutableStateOf<NotificationRules?>(null)
    var features by mutableStateOf(NoFeatures)
    var mediaPreviews by mutableStateOf(MediaPreviewDefaults)
        internal set
    val directory = Directory(client)
    val inbox = InboxModel(client)
    private val muteSounds = MuteSoundPlayer(context)
    val call = CallModel(
        client,
        Volumes(context, client),
        SoundboardModel(context, client, scope, toasts),
    ) { if (preferences.now.muteSounds) muteSounds.play(it) }
    val blocks = Blocks()
    var advanced by mutableStateOf<Advanced?>(null)
        internal set
    val packs = PacksModel(client, toasts)
    var settings by mutableStateOf(SettingsModel(client, toasts, ::failed))
        internal set
    var manage by mutableStateOf<ManageModel?>(null)
        private set

    fun manage(id: String): ManageModel {
        manage?.takeIf { it.id == id }?.let { return it }
        val space = rooms.spaces.any { it.id == id } || rooms.room(id)?.isSpace == true
        val spaceId = rooms.view.space.takeIf { !space }
        val later = { act: () -> Unit ->
            launch {
                delay(SYNC_TIME_MS)
                act()
            }
            Unit
        }
        return ManageModel(client, id, space, spaceId, rooms.room(id)?.rights, later)
            .also { manage = it }
    }

    fun placeName(id: String) = rooms.room(id)?.name
        ?: rooms.spaces.firstOrNull { it.id == id }?.name
        ?: rooms.view.space?.let(rooms::channelsOf)?.firstOrNull { it.id == id }?.name
        ?: id

    fun personName(userId: String) =
        people.name(userId, rooms.directWith(userId)?.name ?: localPart(userId))

    internal var followed: String? = null
    private var before: Screen? = null
    var overlay by mutableStateOf<Overlay?>(null)
    internal var encryptionPrompted = false
    var people by mutableStateOf(PeopleModel(client, ""))
        internal set
    val newVersion = NewVersion(client, preferences, scope)
    var rooms by mutableStateOf(RoomsModel(client, people, preferences, scope))
        internal set

    var chat by mutableStateOf<ChatModel?>(null)
        internal set
    val files = MediaFiles(context, client, toasts, scope)
    var transfers by mutableStateOf(transfersOf(""))
        private set
    private val offered = MutableStateFlow(emptyList<Transfer>())
    val offers = offered.asStateFlow()
    val avatars = Avatars(scope, client::loadAvatar)
    val pictures = Pictures(scope, client::loadMedia)
    val emoji = EmojiModel(client, scope)
    val gifs = GifModel(client, scope, toasts)
    private val loadedPictures = listOf(pictures, emoji.images, gifs.previews)
    val events = AppEvents(this)
    val previews = PreviewsModel(client, scope, preferences) { chat?.room?.encrypted == true }
    var edits by mutableStateOf<List<Revision>?>(null)
        internal set
    var source by mutableStateOf<String?>(null)
        internal set
    val clock by derivedStateOf { Clock(ZoneId.systemDefault(), preferences.now.clock24h) }
    internal var pendingOpen: String? = null
    val push = Push(context, client)
    private var shown = false

    fun change(update: (Choices) -> Choices) {
        val showedRoomChanges = preferences.now.showRoomChanges
        preferences.change(update)
        applyPrivacy()
        applyDeviceChoices()
        followPush()
        rooms.refresh()
        if (preferences.now.showRoomChanges != showedRoomChanges) {
            reopenRoom()
        }
    }

    init {
        applyDeviceChoices()
    }

    private fun applyDeviceChoices() {
        client.setShowsRoomChanges(preferences.now.showRoomChanges)
        client.setQuietBesideComputer(preferences.now.quietBesideComputer)
        client.setHidesAddress(preferences.now.hidesAddressInCalls, preferences.now.hidesAddress)
    }

    fun applyCrashReports() {
        allowCrashReports(preferences.crashReports)
        client.sendCrashReports()
    }

    fun mayNotify(event: Event) = event !is Event.Notification ||
        preferences.now.notifications && blocks.person(event.senderId) == null

    internal fun applyPrivacy() =
        client.setPrivacy(preferences.now.readReceipts, preferences.now.typingNotices)

    internal fun followPush() {
        val user = (screen as? Screen.Chats)?.userId ?: return
        if (shown) push.follow(user, preferences.now.push)
    }

    fun launch(act: suspend CoroutineScope.() -> Unit) = scope.launch(block = act)

    fun addAccount() {
        chat?.storeDrafts()
        chat?.discardVoice()
        files.close()
        before = screen
        page = null
        screen = Screen.Login(LoginState(client))
    }

    val canGoBack get() = before != null

    fun goBack() {
        before?.let {
            client.cancelLogin()
            screen = it
            before = null
        }
    }

    fun clearCache() {
        files.close()
        launch {
            withContext(Dispatchers.IO) {
                context.cacheDir.listFiles().orEmpty()
                    .filter { it.name != UPLOADS || !transfers.working }
                    .forEach { it.deleteRecursively() }
            }
            toasts.info("Deleted.")
        }
    }

    fun openProfile(userId: String, name: String, avatar: MediaRef?) {
        people.openCard(userId, chat?.room?.id, rooms.view.space)
        overlay = Overlay.Profile(userId, name, avatar)
    }

    fun showsTransfersOf(userId: String): Boolean {
        val covered = page != null || call.state != null && call.open
        val open = if (userId == people.userId) devicesOpen else chat?.room?.directUser == userId
        return open && !covered
    }

    private fun transfersOf(userId: String) = TransfersModel(
        context,
        client,
        scope,
        toasts,
        userId,
        { files, send -> decide(files, directly = true, send) },
        { shown && showsTransfersOf(it) },
    ) { waiting ->
        offered.value = waiting
        rooms.offersChanged(waiting.mapTo(HashSet()) { it.userId })
    }

    fun answerAuth(answer: AuthAnswer) {
        auth?.let { client.answerAuth(it.id, answer) }
        auth = null
    }

    fun pause() {
        shown = false
        chat?.storeDrafts()
        chat?.setActive(false)
        call.appShown(false)
        client.profile(ProfileCommand.PausePresence(true))
    }

    fun resume() {
        shown = true
        followPush()
        transfers.keepAlive()
        chat?.setActive(true)
        call.appShown(true)
        client.profile(ProfileCommand.PausePresence(false))
        loadPicturesAgain()
    }

    internal fun loadPicturesAgain() {
        avatars.forgetFailed()
        loadedPictures.forEach(Pictures::forgetFailed)
    }

    internal fun chatOf(roomId: String) = chat?.takeIf { it.room.id == roomId }

    internal fun leave(userId: String = "") {
        chat?.discardVoice()
        files.close()
        loadPicturesAgain()
        chat = null
        auth = null
        locked = false
        pendingOpen = null
        overlay = null
        page = null
        manage = null
        rules = null
        mediaPreviews = MediaPreviewDefaults
        features = NoFeatures
        before = null
        settings = SettingsModel(client, toasts, ::failed).also {
            it.accounts = settings.accounts
            it.active = settings.active
        }
        transfers.close()
        transfers = transfersOf(userId)
        call.elsewhere = null
        rooms.close()
        people = PeopleModel(client, userId)
        rooms = RoomsModel(client, people, preferences, scope)
    }

    fun failed(problem: Problem) {
        settings.making = null
        val offline = rooms.view.connection != Connection.ONLINE
        if (!problem.cancelled && !(offline && problem.offline)) {
            toasts.error(problem.message)
        }
    }
}
