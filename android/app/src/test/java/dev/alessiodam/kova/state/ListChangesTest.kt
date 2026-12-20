package dev.alessiodam.kova.state

import kotlin.random.Random
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

private const val STEPS = 20_000

class ListChangesTest {
    private var broken = 0
    private val list = FollowedList<Int> { broken += 1 }

    @Test
    fun nothingCountsBeforeTheWholeListCame() {
        assertFalse(list.apply(listOf(ListChange.PushBack(1), ListChange.Remove(5u))))
        assertEquals(emptyList<Int>(), list.items)
        assertTrue(list.apply(listOf(ListChange.Reset(listOf(1)), ListChange.PushBack(2))))
        assertEquals(listOf(1, 2), list.items)
        assertEquals(0, broken)
    }

    @Test
    fun anEmptiedListWaitsForTheWholeOneAgain() {
        list.apply(listOf(ListChange.Reset(listOf(1, 2))))
        list.restart()
        assertFalse(list.apply(listOf(ListChange.Remove(1u), ListChange.PushBack(3))))
        assertEquals(emptyList<Int>(), list.items)
        assertEquals(0, broken)
    }

    @Test
    fun aChangeThatDoesNotFitLeavesTheListAloneAndIsReportedOnce() {
        val unfit = listOf(
            ListChange.Insert(3u, 0),
            ListChange.Set(2u, 0),
            ListChange.Remove(2u),
            ListChange.Remove(UInt.MAX_VALUE),
            ListChange.Truncate(3u),
        )
        for ((index, change) in unfit.withIndex()) {
            list.apply(listOf(ListChange.Reset(listOf(1, 2))))
            assertFalse(list.apply(listOf(change, ListChange.PopBack, change)))
            assertEquals(listOf(1, 2), list.items)
            assertEquals(index + 1, broken)
        }
        for (change in listOf(ListChange.PopFront, ListChange.PopBack)) {
            list.apply(listOf(ListChange.Reset(emptyList())))
            assertFalse(list.apply(listOf(change)))
        }
        assertEquals(unfit.size + 2, broken)
    }

    @Test
    fun theLastFittingPlacesAreTaken() {
        list.apply(listOf(ListChange.Reset(listOf(1, 2)), ListChange.Insert(2u, 3)))
        list.apply(listOf(ListChange.Set(2u, 4), ListChange.Truncate(3u), ListChange.Remove(2u)))
        assertEquals(listOf(1, 2), list.items)
        assertEquals(0, broken)
    }

    @Test
    fun aCopyStaysLikeItsSource() {
        val random = Random(7)
        val source = ArrayList<Int>()
        list.apply(listOf(ListChange.Reset(emptyList())))
        repeat(STEPS) {
            val value = random.nextInt()
            val at = random.nextInt(source.size + 1)
            val row = at.coerceAtMost(source.size - 1)
            val values = List(random.nextInt(4)) { it }
            val change = when (random.nextInt(if (source.isEmpty()) 6 else 11)) {
                0 -> ListChange.Append(values).also { source += values }
                1 -> ListChange.PushFront(value).also { source.add(0, value) }
                2 -> ListChange.PushBack(value).also { source += value }
                3 -> ListChange.Insert(at.toUInt(), value).also { source.add(at, value) }
                4 -> ListChange.Clear.also { source.clear() }
                5 -> ListChange.Reset(values).also {
                    source.clear()
                    source += values
                }
                6 -> ListChange.PopFront.also { source.removeAt(0) }
                7 -> ListChange.PopBack.also { source.removeAt(source.lastIndex) }
                8 -> ListChange.Set(row.toUInt(), value).also { source[row] = value }
                9 -> ListChange.Remove(row.toUInt()).also { source.removeAt(row) }
                else -> ListChange.Truncate(at.toUInt()).also {
                    source.subList(at, source.size).clear()
                }
            }
            assertTrue(list.apply(listOf(change)))
            assertEquals(source, list.items)
        }
        assertEquals(0, broken)
    }
}
