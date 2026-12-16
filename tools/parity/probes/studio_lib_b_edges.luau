-- What Roblox's reference leaves open for the bit32, utf8, debug, task and Luau-globals members, for Studio to record: how
-- bit32 turns a fractional number into an integer (the page says "rounded to the nearest whole number"), utf8.charpattern's
-- exact bytes (the page writes %z), tonumber with a sign in a base other than 10, debug.info with a repeated option and past
-- the stack's top, debug.traceback with no message, task.synchronize outside an Actor in a serial phase, loadstring on a
-- client, _VERSION's text, and what getmetatable, tostring and typeof give for a few plain values
-- members: bit32.band, bit32.rshift, utf8.charpattern, tonumber, debug.info, debug.traceback, task.synchronize
-- members: loadstring, _VERSION, getmetatable, tostring, typeof
P.sync()

-- fractional inputs
for _, Value in { 0.5, 1.5, 2.5, 2.7, -0.5, -2.7, 4294967295.5 } do
	print("bit32-band " .. P.num(Value) .. " " .. P.try(bit32.band, Value))
end
print("bit32-rshift-fraction " .. P.try(bit32.rshift, 7.9, 1))
print("bit32-band-none " .. P.try(bit32.band))
-- the pattern's bytes
print("charpattern-bytes " .. table.concat({ string.byte(utf8.charpattern, 1, -1) }, " "))
-- a sign in another base
print("tonumber-negative-base16 " .. P.try(tonumber, "-ff", 16))
print("tonumber-space-base16 " .. P.try(tonumber, " ff ", 16))
print("tonumber-base-37 " .. P.try(tonumber, "1", 37))
-- debug.info's edges
print("info-repeated-option " .. P.try(debug.info, 1, "ll"))
print("info-unknown-option " .. P.try(debug.info, 1, "x"))
print("info-past-top " .. P.try(debug.info, 200, "sl"))
print("info-anonymous-name " .. P.try(debug.info, function() end, "n"))
-- traceback with no message, and with a non-string one
print("traceback-no-message-first-char " .. P.try(function()
	return string.sub(debug.traceback(), 1, 1) == "\n"
end))
print("traceback-number-message " .. P.try(function()
	return type(debug.traceback(12))
end))
-- synchronize in a serial phase outside an Actor (in a thread of its own, should it suspend)
local Synchronized = "suspended"
task.spawn(function()
	Synchronized = P.try(task.synchronize)
end)
for _ = 1, 3 do
	task.wait()
end
print("synchronize-serial-outside-actor " .. Synchronized)
-- loadstring on a client
print("loadstring " .. P.try(function()
	local Function, Message = loadstring("return 1")
	return type(Function), type(Message)
end))
print("VERSION " .. tostring(_VERSION))
print("getmetatable-number " .. P.try(getmetatable, 1))
print("getmetatable-function " .. P.try(getmetatable, print))
print("tostring-plain " .. P.try(tostring, nil) .. " / " .. P.try(tostring, true) .. " / " .. P.try(tostring, 12) .. " / " .. P.try(tostring, 0.1))
print("typeof-plain " .. table.concat({ typeof(nil), typeof(1), typeof("s"), typeof({}), typeof(vector.create(1, 2, 3)), typeof(game), typeof(Enum.NormalId), typeof(Enum.NormalId.Top) }, " "))
