-- parity: loopback web
-- An experience's events, as Roblox's reference states them (expected/loopback/docs_web_events.txt names the page).
-- The answers come from a made-up client profile, web-profile.json (`loopback web`): no real user, group or item, and no request.
-- members: SocialService:GetUpcomingExperienceEventsAsync, SocialService:GetExperienceEventAsync, SocialService:GetEventRsvpStatusAsync
--- client
local Social = game:GetService("SocialService")
-- "The array includes only events that are currently active or have not yet ended, excluding cancelled, moderated, or unpublished
-- events. Results are sorted so the soonest start time appears first."
local Upcoming = Social:GetUpcomingExperienceEventsAsync()
for _, Event in Upcoming do
	print("upcoming", Event.Title, Event.HasStarted, Event.HasEnded, Event.Status)
end
-- "each with the same structure described in SocialService:GetExperienceEventAsync()": StartTime (dictionary) with Day, Year, Month,
-- Minute, Millisecond, Hour and Second
local Event = Social:GetExperienceEventAsync(Upcoming[2].Id)
local Start = Event.StartTime
print("event", typeof(Event.Id), Event.Title == Upcoming[2].Title, Start.Year, Start.Month, Start.Day, Start.Hour, Start.Minute, Start.Second, Start.Millisecond)
print("ended", Social:GetExperienceEventAsync("9100000000000000004").HasEnded, Social:GetExperienceEventAsync("9100000000000000005").Status)
-- "If the event cannot be found, belongs to a different experience, or the response is malformed, this method returns `nil`."
print("unknown", Social:GetExperienceEventAsync("1"))
-- "Returns the local player's RSVP status for the given event"; "If the player has not RSVP'd to the event, this will return
-- RsvpStatus.None."; "If the event has already started, this method will return an error."
print("rsvp", Social:GetEventRsvpStatusAsync("9100000000000000002"), Social:GetEventRsvpStatusAsync("9100000000000000001"))
print("rsvp started", (pcall(Social.GetEventRsvpStatusAsync, Social, "9100000000000000003")))
