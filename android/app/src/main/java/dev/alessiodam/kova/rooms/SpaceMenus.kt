package dev.alessiodam.kova.rooms

import androidx.compose.runtime.Composable
import dev.alessiodam.kova.core.ChannelKind
import dev.alessiodam.kova.core.MembershipChange
import dev.alessiodam.kova.core.Place
import dev.alessiodam.kova.core.RoomCommand
import dev.alessiodam.kova.core.RoomRights
import dev.alessiodam.kova.core.ServerCommand
import dev.alessiodam.kova.spaces.CreateTarget
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.Overlay
import dev.alessiodam.kova.state.Page
import dev.alessiodam.kova.state.allows
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.ui.MenuRow
import dev.alessiodam.kova.ui.Sheet

@Composable
fun SpaceMenu(state: AppState, id: String, onClosed: () -> Unit) {
    val name = state.rooms.spaces.firstOrNull { it.id == id }?.name.orEmpty()
    val hidden = state.preferences.now.hideMutedRooms
    val rights = state.rooms.rights(id)
    Sheet(onClosed, title = name) { sheet ->
        MenuRow(Icons.CheckAll, "Mark all as read", {
            sheet.close { state.client.changeMembership(MembershipChange.MarkSpaceRead(id)) }
        })
        MenuRow(Icons.Link, "Copy link", {
            sheet.close { state.client.room(RoomCommand.MakeLink(id, null)) }
        })
        MenuRow(notifyIcon(state.rules?.spaces?.get(id)), "Notifications", {
            sheet.step { state.overlay = Overlay.Notify(id, name, true) }
        }, opens = true)
        Divider()
        if (rights.allows(RoomRights::invite)) {
            MenuRow(Icons.AccountPlus, "Invite people", {
                sheet.close { state.page = Page.Invite(id) }
            })
        }
        MenuRow(Icons.Settings, "Space settings", {
            sheet.close { state.page = Page.RoomSettings(id) }
        })
        MenuRow(Icons.AccountEdit, "Space profile", {
            sheet.step { state.overlay = Overlay.SpaceProfile(id, name) }
        })
        if (rights.allows(RoomRights::manageRooms)) {
            MenuRow(Icons.Channel, "Create room", {
                val target = CreateTarget(id, null, ChannelKind.ROOM)
                sheet.step { state.overlay = Overlay.Create(target) }
            })
            MenuRow(Icons.FolderPlus, "Create category", {
                val target = CreateTarget(id, null, ChannelKind.CATEGORY)
                sheet.step { state.overlay = Overlay.Create(target) }
            })
        }
        MenuRow(
            if (hidden) Icons.Eye else Icons.EyeOff,
            if (hidden) "Show muted rooms" else "Hide muted rooms",
            {
                sheet.close {
                    state.preferences.change { it.copy(hideMutedRooms = !hidden) }
                    state.rooms.refresh()
                }
            },
        )
        Divider()
        MenuRow(Icons.DoorOpen, "Leave space", {
            sheet.close { state.overlay = Overlay.LeaveSpace(id, name) }
        }, danger = true)
    }
}

@Composable
fun CategoryMenu(state: AppState, row: SidebarRow.Category, onClosed: () -> Unit) {
    val space = state.rooms.view.space ?: return
    Sheet(onClosed, title = row.name) { sheet ->
        if (state.rooms.rights(row.id).allows(RoomRights::manageRooms)) {
            MenuRow(Icons.Channel, "Create room", {
                val target = CreateTarget(space, row.id, ChannelKind.ROOM)
                sheet.step { state.overlay = Overlay.Create(target) }
            })
            MenuRow(Icons.FolderPlus, "Create category inside", {
                val target = CreateTarget(space, row.id, ChannelKind.CATEGORY)
                sheet.step { state.overlay = Overlay.Create(target) }
            })
        }
        MenuRow(Icons.Settings, "Category settings", {
            sheet.close { state.page = Page.RoomSettings(row.id) }
        })
        if (state.rooms.mayArrange(space, row.id)) {
            MoveRows(state, sheet, space, row.id)
        }
    }
}

@Composable
fun MoveSheet(state: AppState, move: Overlay.MoveTo, onClosed: () -> Unit) {
    val categories = state.rooms.channelsOf(move.spaceId)
        .filter { it.kind == ChannelKind.CATEGORY && it.id != move.id }
    Sheet(onClosed, title = "Move to category") { sheet ->
        (listOf(move.spaceId to "No category") + categories.map { it.id to it.name })
            .filter { (id, _) -> state.rooms.rights(id).allows(RoomRights::manageRooms) }
            .forEach { (id, name) ->
                MenuRow(Icons.FolderMove, name, {
                    sheet.close {
                        val command =
                            ServerCommand.MoveChannel(move.spaceId, move.id, Place.Into(id))
                        state.client.server(command)
                    }
                })
            }
    }
}
