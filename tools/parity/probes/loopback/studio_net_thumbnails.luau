-- parity: loopback
-- What Players:GetUserThumbnailAsync answers for a public account (Roblox's own, user 1), by the thumbnail's type and size: the
-- reference says a content URL and whether the image is ready, but not the URL's form.
-- members: Players:GetUserThumbnailAsync
local Players = game:GetService("Players")
local function Report()
	for _, Type in { Enum.ThumbnailType.HeadShot, Enum.ThumbnailType.AvatarBust, Enum.ThumbnailType.AvatarThumbnail } do
		for _, Size in { Enum.ThumbnailSize.Size48x48, Enum.ThumbnailSize.Size420x420 } do
			print(Type.Name, Size.Name, P.try(function()
				return Players:GetUserThumbnailAsync(1, Type, Size)
			end))
		end
	end
	print("another user", P.try(function()
		return Players:GetUserThumbnailAsync(156, Enum.ThumbnailType.HeadShot, Enum.ThumbnailSize.Size100x100)
	end))
end
--- server
Report()
--- client
Report()
