package dev.alessiodam.kova

import dev.alessiodam.kova.core.Access
import dev.alessiodam.kova.core.CustomRole
import dev.alessiodam.kova.core.History
import dev.alessiodam.kova.core.ServerAccess
import dev.alessiodam.kova.manage.Draft
import dev.alessiodam.kova.manage.emailIn
import dev.alessiodam.kova.manage.roleProblem
import dev.alessiodam.kova.manage.with
import dev.alessiodam.kova.manage.within
import dev.alessiodam.kova.manage.without
import dev.alessiodam.kova.packs.freeCode
import dev.alessiodam.kova.spaces.isUserId
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ManageTest {
    @Test
    fun allowingOneServerKeepsYourOwnAndRemovingAllBringsEveryoneBack() {
        val open = ServerAccess(listOf("*"), emptyList(), false)
        val one = open.with(" Matrix.org ", true, "localhost")!!
        assertEquals(listOf("localhost", "matrix.org"), one.allowed)
        assertNull(one.with("@bob:evil", false, "localhost"))
        assertEquals(listOf("*"), one.without("localhost", true).without("matrix.org", true).allowed)
    }

    @Test
    fun aSettingYouMayNoLongerChangeKeepsItsValue() {
        val before = Draft(Access.INVITE_ONLY, emptyList(), false, History.MEMBERS, false)
        val draft = before.copy(access = Access.PUBLIC, guests = true)
        val rights = sampleRights(false).copy(setGuests = true)
        assertEquals(before.copy(guests = true), draft.within(rights, before))
    }

    @Test
    fun rolesNeedAFreeNameAndLevel() {
        val known = listOf(CustomRole("Helper", 25))
        assertNull(roleProblem("Guide", "30", known))
        assertEquals("Another role already has this name.", roleProblem("helper", "30", known))
        assertEquals("The level must be between 1 and 99.", roleProblem("Guide", "100", known))
    }

    @Test
    fun onlyWholeEmailAddressesCount() {
        assertEquals("bob@example.org", emailIn("bob@example.org"))
        listOf("bob", "@bob:example.org", "bob@example", "bob@.org", "a b@c.org")
            .forEach { assertNull(it, emailIn(it)) }
    }

    @Test
    fun creatorsAreWholeMatrixIds() {
        assertTrue(isUserId("@a:x"))
        listOf("bob", "@bob", "@:x", "@bob:").forEach { assertFalse(it, isUserId(it)) }
    }

    @Test
    fun takenShortcodesGetANumber() {
        assertEquals("cat_3", freeCode("cat", setOf("cat", "cat_2")))
    }
}
