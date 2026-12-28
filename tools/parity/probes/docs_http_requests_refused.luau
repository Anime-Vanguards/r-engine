-- HttpService's requests where Roblox's pages say they cannot go (expected/server/docs_http_requests_refused.txt names the page): from a
-- server of a place that never allowed HTTP requests. Each line says only whether the call errors: the page quotes no error text. No
-- page pins what a client gets, so its side has no expected file here. The URL is under .invalid, so nothing could be reached even if
-- a request went out.
-- asked by studio_http_client_requests: What a client gets from the same three calls, with the error's text, recorded in Studio.
-- members: HttpService:GetAsync, HttpService:PostAsync, HttpService:RequestAsync
local HttpService = game:GetService("HttpService")
-- docs (server): https://create.roblox.com/docs/cloud-services/http-service: "The `GetAsync()`, `PostAsync()`, and `RequestAsync()`
-- methods aren't enabled by default. To send requests, you must Allow HTTP Requests"
local Side = if game:GetService("RunService"):IsServer() then "server" else "client"
local Url = "https://docs-probe.invalid/"
local function Outcome(Label, Function)
	local Ok = pcall(Function)
	print(Side .. " " .. Label .. " " .. (if Ok then "returns" else "errors"))
end
Outcome("get-async", function()
	return HttpService:GetAsync(Url)
end)
Outcome("post-async", function()
	return HttpService:PostAsync(Url, "{}")
end)
Outcome("request-async", function()
	return HttpService:RequestAsync({ Url = Url, Method = "GET" })
end)
