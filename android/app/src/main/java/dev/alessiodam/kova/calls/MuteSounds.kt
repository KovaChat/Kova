package dev.alessiodam.kova.calls

enum class MuteSound { MUTE, UNMUTE, DEAFEN, UNDEAFEN }

// What the user asked for and the call has not done yet. Other devices, a handoff, the
// system or a new call also change the sound, and those changes stay silent.
class AskedSound(var muted: Boolean? = null, var deafened: Boolean? = null) {
    fun answer(muted: Boolean, deafened: Boolean): MuteSound? {
        val mute = this.muted == muted
        val deafen = this.deafened == deafened
        if (mute) this.muted = null
        if (deafen) this.deafened = null
        return when {
            deafen -> if (deafened) MuteSound.DEAFEN else MuteSound.UNDEAFEN
            mute -> if (muted) MuteSound.MUTE else MuteSound.UNMUTE
            else -> null
        }
    }
}
