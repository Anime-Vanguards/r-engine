-- Accessory and Accoutrement as Roblox's reference states them (expected/docs_accessory.txt names the pages): a new
-- Accessory's AccessoryType is Unknown (it changes only when equipped through spawning or ApplyDescriptionAsync, or
-- when set), and AttachmentPoint holds the CFrame written
-- members: Accessory.AccessoryType
-- not counted (only type, existence, no-error or a read-back): Accoutrement.AttachmentPoint
local Accessory = Instance.new("Accessory")
-- "Is AccessoryType.Unknown unless you equip the Accessory through the player spawning process or
-- Humanoid:ApplyDescriptionAsync()"
print("accessory-type-default " .. Accessory.AccessoryType.Name)
-- "you can set Enum.AccessoryType to categorize the Accessory item (for example, "Hat" or "Face")"
Accessory.AccessoryType = Enum.AccessoryType.Hat
print("accessory-type-hat " .. Accessory.AccessoryType.Name)
Accessory.AccessoryType = Enum.AccessoryType.Face
print("accessory-type-face " .. Accessory.AccessoryType.Name)

-- "The exact CFrame of the Accoutrement."
Accessory.AttachmentPoint = CFrame.new(0, 0.5, -0.25)
local Point = Accessory.AttachmentPoint
print("attachment-point " .. typeof(Point) .. " " .. P.nums(Point.X, Point.Y, Point.Z))
local Hat = Instance.new("Accoutrement")
Hat.AttachmentPoint = CFrame.new(1, 2, 3)
print("accoutrement-point " .. P.nums(Hat.AttachmentPoint.X, Hat.AttachmentPoint.Y, Hat.AttachmentPoint.Z))
print("accessory-is-accoutrement " .. tostring(Accessory:IsA("Accoutrement")))
