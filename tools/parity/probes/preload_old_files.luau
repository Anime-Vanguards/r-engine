-- Files of Roblox's content folder that old places name and that a new install need not hold: which of them ContentProvider:PreloadAsync
-- still loads, a mesh through a SpecialMesh's MeshId and a picture through a Decal's Texture. A name nobody used comes last of each.
-- members: ContentProvider:PreloadAsync, ContentProvider:GetAssetFetchStatus
local ContentProvider = game:GetService("ContentProvider")
local MESHES = {
	"sword", "head", "torso", "leftarm", "rightarm", "leftleg", "rightleg", "headA", "headB", "headC", "headD", "headE", "headF", "headG", "headH", "headI",
	"PaintballGun", "timebomb", "girlhair", "NinjaMask", "pawn", "rook", "bishop", "queen", "king", "knight", "clonewand", "hammer", "rocketlauncher",
	"slingshot", "superball", "trowel", "tophat", "fedora", "crown", "wings", "Hatshoot", "humanoidBrickHead", "sphere", "parity_no_such_mesh",
}
local TEXTURES = {
	"SwordTexture.png", "PaintballGunTex128.png", "bombtex.png", "PaintballIcon.png", "Sword128.png", "Clone.png", "Hammer.png", "Slingshot.png",
	"Rocket.png", "rocketlaunchertex.png", "Superball.png", "Trowel.png", "Bomb.png", "GunCursor.png", "GunWaitCursor.png", "ArrowCursor.png",
	"ArrowFarCursor.png", "DragCursor.png", "advClosed-hand.png", "advCursor-default.png", "face.png", "torso.png", "explosion.png", "sparkle.png",
	"treebark.png", "grass.png", "parity_no_such_picture.png",
}
local Cases, Open = {}, 0
local function Case(Label, Class, Property, Id)
	local Item = Instance.new(Class)
	Item[Property] = Id
	local Entry = { Label = Label, Id = Id, Seen = "nothing" }
	table.insert(Cases, Entry)
	Open += 1
	task.spawn(function()
		pcall(function()
			ContentProvider:PreloadAsync({ Item }, function(_, Status)
				Entry.Seen = Status.Name
			end)
		end)
		Open -= 1
	end)
end
for _, Name in MESHES do
	Case("mesh " .. Name, "SpecialMesh", "MeshId", "rbxasset://fonts/" .. Name .. ".mesh")
end
for _, Name in TEXTURES do
	Case("picture " .. Name, "Decal", "Texture", "rbxasset://textures/" .. Name)
end
local Started = os.clock()
while Open > 0 and os.clock() - Started < 30 do
	task.wait()
end
for _, Entry in Cases do
	print(Entry.Label, Entry.Seen, ContentProvider:GetAssetFetchStatus(Entry.Id).Name)
end
