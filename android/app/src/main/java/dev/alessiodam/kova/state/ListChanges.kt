package dev.alessiodam.kova.state

import dev.alessiodam.kova.core.RoomChange
import dev.alessiodam.kova.core.RoomSummary
import dev.alessiodam.kova.core.TimelineChange
import dev.alessiodam.kova.core.TimelineItem

sealed interface ListChange<out T> {
    data class Append<T>(val values: List<T>) : ListChange<T>
    data object Clear : ListChange<Nothing>
    data class PushFront<T>(val value: T) : ListChange<T>
    data class PushBack<T>(val value: T) : ListChange<T>
    data object PopFront : ListChange<Nothing>
    data object PopBack : ListChange<Nothing>
    data class Insert<T>(val index: UInt, val value: T) : ListChange<T>
    data class Set<T>(val index: UInt, val value: T) : ListChange<T>
    data class Remove(val index: UInt) : ListChange<Nothing>
    data class Truncate(val length: UInt) : ListChange<Nothing>
    data class Reset<T>(val values: List<T>) : ListChange<T>
}

private fun ListChange<*>.fits(size: UInt) = when (this) {
    ListChange.PopFront, ListChange.PopBack -> size > 0u
    is ListChange.Insert -> index <= size
    is ListChange.Set -> index < size
    is ListChange.Remove -> index < size
    is ListChange.Truncate -> length <= size
    is ListChange.Append, ListChange.Clear, is ListChange.PushFront, is ListChange.PushBack,
    is ListChange.Reset,
    -> true
}

// Keeps a copy of a list of the core in step. An empty or broken copy takes nothing until
// the whole list comes, because changes of an older one can still be on the way.
class FollowedList<T>(private val onBroken: () -> Unit) {
    private val rows = ArrayList<T>()
    private var inStep = false
    val items: List<T> get() = rows

    fun restart() {
        rows.clear()
        inStep = false
    }

    // Says whether the list took anything.
    fun apply(changes: List<ListChange<T>>): Boolean {
        var changed = false
        for (change in changes) {
            if (change is ListChange.Reset) inStep = true
            if (!inStep) continue
            if (change.fits(rows.size.toUInt())) {
                take(change)
                changed = true
            } else {
                inStep = false
                onBroken()
            }
        }
        return changed
    }

    private fun take(change: ListChange<T>) {
        when (change) {
            is ListChange.Append -> rows.addAll(change.values)
            ListChange.Clear -> rows.clear()
            is ListChange.PushFront -> rows.add(0, change.value)
            is ListChange.PushBack -> rows.add(change.value)
            ListChange.PopFront -> rows.removeAt(0)
            ListChange.PopBack -> rows.removeAt(rows.lastIndex)
            is ListChange.Insert -> rows.add(change.index.toInt(), change.value)
            is ListChange.Set -> rows[change.index.toInt()] = change.value
            is ListChange.Remove -> rows.removeAt(change.index.toInt())
            is ListChange.Truncate -> rows.subList(change.length.toInt(), rows.size).clear()
            is ListChange.Reset -> {
                rows.clear()
                rows.addAll(change.values)
            }
        }
    }
}

fun RoomChange.step(): ListChange<RoomSummary> = when (this) {
    is RoomChange.Append -> ListChange.Append(values)
    RoomChange.Clear -> ListChange.Clear
    is RoomChange.PushFront -> ListChange.PushFront(value)
    is RoomChange.PushBack -> ListChange.PushBack(value)
    RoomChange.PopFront -> ListChange.PopFront
    RoomChange.PopBack -> ListChange.PopBack
    is RoomChange.Insert -> ListChange.Insert(index, value)
    is RoomChange.Set -> ListChange.Set(index, value)
    is RoomChange.Remove -> ListChange.Remove(index)
    is RoomChange.Truncate -> ListChange.Truncate(length)
    is RoomChange.Reset -> ListChange.Reset(values)
}

fun <T> TimelineChange.step(row: (TimelineItem) -> T): ListChange<T> = when (this) {
    is TimelineChange.Append -> ListChange.Append(values.map(row))
    TimelineChange.Clear -> ListChange.Clear
    is TimelineChange.PushFront -> ListChange.PushFront(row(value))
    is TimelineChange.PushBack -> ListChange.PushBack(row(value))
    TimelineChange.PopFront -> ListChange.PopFront
    TimelineChange.PopBack -> ListChange.PopBack
    is TimelineChange.Insert -> ListChange.Insert(index, row(value))
    is TimelineChange.Set -> ListChange.Set(index, row(value))
    is TimelineChange.Remove -> ListChange.Remove(index)
    is TimelineChange.Truncate -> ListChange.Truncate(length)
    is TimelineChange.Reset -> ListChange.Reset(values.map(row))
}
