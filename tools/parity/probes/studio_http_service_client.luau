-- HttpService.HttpEnabled where a game script reads and writes it, which the reference leaves open (it "must be toggled on for
-- unpublished experiences", write LocalUserSecurity): its value in a place that never turned it on, and a game script's write; and
-- JSONEncode of a value that is not a table. No request is made (the request methods are docs_http_requests_refused's, GetSecret
-- docs_secret_affixes'). No expected file: it waits for a Studio play test to record it.
-- members: HttpService.HttpEnabled, HttpService:JSONEncode
local HttpService = game:GetService("HttpService")

print("http-enabled " .. P.try(function()
	return HttpService.HttpEnabled
end))
print("http-enabled-write " .. P.try(function()
	HttpService.HttpEnabled = true
	return HttpService.HttpEnabled
end))
print("http-enabled-after " .. P.try(function()
	return HttpService.HttpEnabled
end))
print("encode-number " .. P.try(function()
	return HttpService:JSONEncode(5)
end))
print("encode-string " .. P.try(function()
	return HttpService:JSONEncode("hi")
end))
print("encode-array " .. P.try(function()
	return HttpService:JSONEncode({ 1, 2, 3 })
end))
