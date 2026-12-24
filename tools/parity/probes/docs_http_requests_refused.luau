-- HttpService's requests where Roblox's pages say they cannot go (expected/server/docs_http_requests_refused.txt names the page): from a
-- server of a place that never allowed HTTP requests. Each line says only whether the call errors: the page quotes no error text. A
-- client's calls print the same lines, but no page pins what a client gets, so the client side waits for a recording (no expected
-- file). The URL is under .invalid, so nothing could be reached even if a request went out.
-- not measured (not-recordable): It sends web requests, which our recorder refuses to do, and Roblox's documentation only says what a server gets.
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
