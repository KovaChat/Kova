package dev.alessiodam.kova.rooms

import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import dev.alessiodam.kova.calls.joinCall
import dev.alessiodam.kova.calls.rememberMicrophone
import dev.alessiodam.kova.chat.DateSearch
import dev.alessiodam.kova.core.ChannelKind
import dev.alessiodam.kova.core.MembershipChange
import dev.alessiodam.kova.core.Place
import dev.alessiodam.kova.core.ReportTarget
import dev.alessiodam.kova.core.RoomCommand
import dev.alessiodam.kova.core.RoomPlace
import dev.alessiodam.kova.core.RoomRights
import dev.alessiodam.kova.core.ServerCommand
import dev.alessiodam.kova.spaces.CreateTarget
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.Ask
import dev.alessiodam.kova.state.Overlay
import dev.alessiodam.kova.state.Page
import dev.alessiodam.kova.state.allows
import dev.alessiodam.kova.theme.Icon
import dev.alessiodam.kova.theme.Icons
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Glyph
import dev.alessiodam.kova.ui.ListRow
import dev.alessiodam.kova.ui.MenuRow
import dev.alessiodam.kova.ui.Separator
import dev.alessiodam.kova.ui.Sheet
import dev.alessiodam.kova.ui.SheetScope

@Composable
fun Divider() = Separator(Modifier.padding(vertical = Sizes.Gap / 2))

@Composable
fun RoomMenu(state: AppState, row: RoomRow, onClosed: () -> Unit) {
    val client = state.client
    val id = row.id
    val space = state.rooms.view.space
    val summary = state.rooms.room(id)
    val withMicrophone = rememberMicrophone(state)
    Sheet(onClosed, title = row.name) { sheet ->
        if (row.unread || row.mentions > 0) {
            MenuRow(Icons.CheckAll, "Mark as read", {
                sheet.close {
                    client.changeMembership(MembershipChange.MarkRead(listOf(id)))
                    row.directUser?.let(state.transfers::seenFrom)
                }
            })
        } else if (row.joined) {
            MenuRow(Icons.Message, "Mark as unread", {
                sheet.close { client.room(RoomCommand.SetMarkedUnread(id, true)) }
            })
        }
        MenuRow(Icons.Link, "Copy link", {
            sheet.close { client.room(RoomCommand.MakeLink(id, null)) }
        })
        if (row.joined) {
            val place = summary?.place ?: RoomPlace.NORMAL
            PlaceRow(sheet, Icons.StarOutline, "Favorite", RoomPlace.FAVOURITE, place) {
                client.room(RoomCommand.SetPlace(id, it))
            }
            PlaceRow(sheet, Icons.ArrowDown, "Low priority", RoomPlace.LOW_PRIORITY, place) {
                client.room(RoomCommand.SetPlace(id, it))
            }
            MenuRow(notifyIcon(state.rules?.rooms?.get(id)), "Notifications", {
                sheet.step { state.overlay = Overlay.Notify(id, row.name, false) }
            }, opens = true)
            MenuRow(Icons.Image, "Pictures and videos", {
                sheet.step { state.overlay = Overlay.Previews(id) }
            }, opens = true)
            if (state.features.jumpToDate) {
                MenuRow(Icons.Calendar, "Jump to a date", {
                    sheet.close { state.overlay = Overlay.JumpToDate(DateSearch(id)) }
                })
            }
            if (state.call.state?.roomId == id) {
                MenuRow(Icons.HangUp, "Disconnect", { sheet.close(client::leaveCall) }, danger = true)
            } else if (!row.direct && summary?.rights.allows(RoomRights::call)) {
                MenuRow(Icons.Phone, "Join voice", {
                    withMicrophone { state.joinCall(id) }
                    sheet.close {}
                })
            }
        }
        val arranges = space != null && state.rooms.mayArrange(space, id)
        val manages = row.joined && (space != null || !row.direct)
        if (arranges || manages) {
            Divider()
        }
        if (manages) {
            if (summary?.rights.allows(RoomRights::invite)) {
                MenuRow(Icons.AccountPlus, "Invite people", {
                    sheet.close { state.page = Page.Invite(id) }
                })
            }
            MenuRow(Icons.Settings, "Room settings", {
                sheet.close { state.page = Page.RoomSettings(id) }
            })
        }
        if (space != null && arranges) {
            MoveRows(state, sheet, space, id)
        }
        if (row.joined) {
            Divider()
            MenuRow(Icons.Flag, "Report room", {
                sheet.step {
                    val ask = Ask.Report(ReportTarget.Room(id), row.name)
                    state.overlay = Overlay.Reason(ask)
                }
            }, danger = true)
            if (summary?.serverNotices != true) {
                MenuRow(
                    Icons.DoorOpen,
                    if (row.direct) "Close conversation" else "Leave room",
                    { sheet.close { state.overlay = Overlay.Leave(id, row.name, row.direct) } },
                    danger = true,
                )
            }
        }
    }
}

@Composable
fun MoveRows(state: AppState, sheet: SheetScope, space: String, id: String) {
    val move = { place: Place ->
        sheet.close { state.client.server(ServerCommand.MoveChannel(space, id, place)) }
    }
    MenuRow(Icons.ChevronUp, "Move up", { move(Place.Up) })
    MenuRow(Icons.ChevronDown, "Move down", { move(Place.Down) })
    MenuRow(Icons.FolderMove, "Move to category", {
        sheet.step { state.overlay = Overlay.MoveTo(space, id) }
    }, opens = true)
}

@Composable
private fun PlaceRow(
    sheet: SheetScope,
    icon: Icon,
    name: String,
    place: RoomPlace,
    current: RoomPlace,
    onPlace: (RoomPlace) -> Unit,
) {
    val there = current == place
    ListRow(
        name,
        onClick = { sheet.close { onPlace(if (there) RoomPlace.NORMAL else place) } },
        leading = { Glyph(icon) },
    ) {
        if (there) Glyph(Icons.Check, label = "On")
    }
}

@Composable
fun AddMenu(state: AppState, onClosed: () -> Unit) {
    Sheet(onClosed) { sheet ->
        MenuRow(
            Icons.Add,
            "Create a space",
            { sheet.step { state.overlay = Overlay.Create(null) } },
            detail = "Your own group of rooms, with roles and invites.",
        )
        MenuRow(
            Icons.Channel,
            "Create a room",
            { sheet.step { state.overlay = Overlay.Create(CreateTarget(null, null, ChannelKind.ROOM)) } },
            detail = "A private room for the people you invite, without a space.",
        )
        MenuRow(
            Icons.Compass,
            "Explore public spaces",
            { sheet.close { state.page = Page.Explore } },
            detail = "Browse public rooms and spaces on your homeserver or another one.",
        )
        MenuRow(
            Icons.LogIn,
            "Join with an address",
            { sheet.close { state.page = Page.Find } },
            detail = "Join a space or room, or message someone.",
        )
    }
}
