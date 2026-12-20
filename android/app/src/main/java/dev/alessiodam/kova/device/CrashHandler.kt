package dev.alessiodam.kova.device

import dev.alessiodam.kova.BuildConfig
import dev.alessiodam.kova.core.reportCrash
import dev.alessiodam.kova.core.setCrashReports
import dev.alessiodam.kova.core.setSystemDetails

private const val OWN_PACKAGE = "dev.alessiodam.kova"
private const val MOST_FRAMES = 60
private const val MOST_CAUSES = 10

class CrashHandler(private val before: Thread.UncaughtExceptionHandler?) :
    Thread.UncaughtExceptionHandler {
    override fun uncaughtException(thread: Thread, problem: Throwable) {
        try {
            val crash = crashOf(problem)
            reportCrash(crash.kind, "", crash.frames)
        } catch (_: Throwable) {
        } finally {
            before?.uncaughtException(thread, problem)
        }
    }
}

data class CrashPlace(val kind: String, val frames: List<String>)

fun crashOf(problem: Throwable): CrashPlace {
    val causes = generateSequence(problem) { it.cause }.take(MOST_CAUSES).toList().asReversed()
    val stack = causes.flatMap { it.stackTrace.asList() }
    val top = stack.firstOrNull { it.className.startsWith(OWN_PACKAGE) } ?: stack.firstOrNull()
    val name = causes.first().javaClass.name
    return CrashPlace(
        if (top == null) name else "$name at ${top.fileName}:${top.lineNumber}",
        stack.take(MOST_FRAMES).map { "${it.className}.${it.methodName}" },
    )
}

fun allowCrashReports(choice: Boolean?) {
    setSystemDetails(systemName, modelName)
    setCrashReports(!BuildConfig.DEBUG && choice == true)
}
