-- HttpService's web members called from a client, whose outcomes the reference does not quote: GetAsync, PostAsync and
-- RequestAsync (requests "sent from experience servers"), GetSecret, CreateWebStreamClient ("available in Studio only"),
-- reading HttpEnabled, and JSONEncode of a value that is not a table. The URL is under .invalid, so nothing could be reached
-- even if a request went out. No expected file: it waits for a Studio play test's client to record it.
-- members: HttpService:GetAsync, HttpService:PostAsync, HttpService:RequestAsync, HttpService:GetSecret
-- members: HttpService:CreateWebStreamClient, HttpService.HttpEnabled, HttpService:JSONEncode
local HttpService = game:GetService("HttpService")
local Url = "https://docs-probe.invalid/"

print("get-async " .. P.try(function()
	return HttpService:GetAsync(Url)
end))
print("post-async " .. P.try(function()
	return HttpService:PostAsync(Url, "{}")
end))
print("request-async " .. P.try(function()
	return typeof(HttpService:RequestAsync({ Url = Url, Method = "GET" }))
end))
print("get-secret " .. P.try(function()
	return typeof(HttpService:GetSecret("DocsProbeSecret"))
end))
print("web-stream " .. P.try(function()
	return typeof(HttpService:CreateWebStreamClient(Enum.WebStreamClientType.RawStream, { Url = Url, Method = "GET" }))
end))
print("http-enabled-type " .. P.try(function()
	return type(HttpService.HttpEnabled)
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
