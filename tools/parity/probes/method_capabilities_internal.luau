-- Every method of InsertService, VoiceChatInternal and the classes the engine reference does not list, read and called with nothing at
-- all (no self), which runs none of them, as method_capabilities.luau reads the other classes'. In a probe of its own, as a Studio
-- recording names none of them.
local function Answer(Method, ...)
	local Ok, Problem = pcall(Method, ...)
	return if Ok then "ran" else P.err(Problem)
end
-- What a call with nothing at all says, shortly: the capability it lacks, or that it asks for a self
local function Short(Name, Text)
	local Named, Capability = string.match(Text, "^The current thread cannot call '(%w+_?%w*)' %(lacking capability (%w+)%)$")
	if Named == Name then
		return Capability
	elseif Text == `Expected ':' not '.' calling member function {Name}` then
		return "open"
	end
	return Text
end
local function Check(Owner, Make, Names)
	local Made, Object = pcall(Make)
	if not Made then
		print(Owner, "not made", P.err(Object))
		return
	end
	local Groups, Order = {}, {}
	for _, Name in string.split(Names, " ") do
		local Read, Method = pcall(function()
			return (Object :: any)[Name]
		end)
		local Said = if Read and type(Method) == "function" then Short(Name, Answer(Method)) else "no function " .. P.err(Method)
		if not Groups[Said] then
			Groups[Said] = {}
			table.insert(Order, Said)
		end
		table.insert(Groups[Said], Name)
	end
	table.sort(Order)
	for _, Said in Order do
		print(Owner, Said .. ":", table.concat(Groups[Said], " "))
	end
end
local Rows = {
	{ "AnimationFromVideoCreatorService", function() return game:GetService("AnimationFromVideoCreatorService") end, "CreateJob DownloadJobResult FullProcess GetJobStatus" },
	{ "Annotation", function() return Instance.new("Annotation") end, "GetRequests GetStringUniqueId IsThreadParent" },
	{ "AudioWindSynthesizer", function() return Instance.new("AudioWindSynthesizer") end, "GetConnectedWires GetInputPins GetOutputPins" },
	{ "ControlState", function() return Instance.new("ControlState") end, "AddBoolField AddCFrameField AddInstanceField AddIntField AddNumberField AddUnitVector3Field AddVector2Field AddVector3Field GetChangedState GetReplicationWeight GetState HasField SetField UpdateFields" },
	{ "FeatureMatchingService", function() return game:GetService("FeatureMatchingService") end, "CreateSearchParams CreateTable Load LoadAsync" },
	{ "FeatureMatchingTable", function() return Instance.new("FeatureMatchingTable") end, "GetSchema" },
	{ "GenericChallengeService", function() return game:GetService("GenericChallengeService") end, "SignalChallengeAbandoned SignalChallengeCompleted SignalChallengeInvalidated SignalChallengeLoaded SignalChallengeRequired" },
	{ "HttpRbxApiService", function() return game:GetService("HttpRbxApiService") end, "GetAsyncFullUrl GetDocumentationUrl PostAsyncFullUrl RequestLimitedAsync" },
	{ "InstanceExtensionsService", function() return game:GetService("InstanceExtensionsService") end, "CountChildren" },
	{ "InstanceRegistryService", function() return game:GetService("InstanceRegistryService") end, "GetIdentity" },
	{ "MemStorageService", function() return game:GetService("MemStorageService") end, "Bind BindAndFire Call Fire GetItem HasItem RemoveItem SetItem" },
	{ "MicroProfilerService", function() return game:GetService("MicroProfilerService") end, "DumpToFileAsync GetDataInRange GetDataSize ProcessCommand" },
	{ "MomentsService", function() return game:GetService("MomentsService") end, "CheckMomentTextStatusAsync CreatePostAsync FetchPostAsync GenerateMomentTextAsync" },
	{ "NotificationService", function() return game:GetService("NotificationService") end, "ActionEnabled ActionTaken CancelAllNotification CancelNotification GetScheduledNotifications ScheduleNotification SubscribeToRccEventNamespace SubscribeToTopic SwitchedToAppShellFeature UnsubscribeFromTopic" },
	{ "Path3D", function() return Instance.new("Path3D") end, "GetControlPoint GetControlPoints GetLength GetMaxControlPoints GetPositionOnCurve GetPositionOnCurveArcLength GetSegmentCount GetTangentOnCurve GetTangentOnCurveArcLength InsertControlPoint RemoveControlPoint SetControlPoints UpdateControlPoint" },
	{ "PermissionsService", function() return game:GetService("PermissionsService") end, "GetIsThirdPartyAssetAllowed GetIsThirdPartyPurchaseAllowed GetIsThirdPartyTeleportAllowed GetPermissions SetPermissions" },
	{ "PlacesService", function() return game:GetService("PlacesService") end, "StartPlaySolo StopPlaySolo" },
	{ "PopLatencyService", function() return game:GetService("PopLatencyService") end, "GetForcedPop GetSnapshot IsEnabled SetForcedPop" },
	{ "QueueService", function() return game:GetService("QueueService") end, "GetStandardQueue" },
	{ "RenderingTest", function() return Instance.new("RenderingTest") end, "RenderdocTriggerCapture" },
	{ "ServiceVisibilityService", function() return game:GetService("ServiceVisibilityService") end, "SetServiceVisibilityPreference" },
	{ "StartupMessageService", function() return game:GetService("StartupMessageService") end, "ExecuteActionButton GetStartupMessage" },
	{ "StylingService", function() return game:GetService("StylingService") end, "GetAppliedStyles GetStyleInfo GetStyleSheetDerivesChain GetStyleSheetInfo UpdateUnitTestOnly" },
	{ "TextDocument", function() return Instance.new("TextDocument") end, "ReadAsync" },
	{ "UGCValidationService", function() return game:GetService("UGCValidationService") end, "AreInstanceTreesEquivalent CalculateAverageEditableCageMeshDistance CalculateBodyMaxCageDistance CalculateEditableMeshInsideMeshPercentage CalculateEditableMeshModifiedCageBoundingBox CalculateEditableMeshNumModifiedCageUVsInSet CalculateEditableMeshTotalSurfaceArea CalculateEditableMeshUniqueUVCount CanLoadAsset CheckEditableMeshInCameraFrustum CreateEditableImageFromBinaryStringRobloxOnly CreateEditableImageOriginalSizeAsync CreateEditableMeshFromBinaryStringRobloxOnly DoesMeshHaveSkinningData DoesSurfaceAppearanceMatchTexturePackAsync FetchAssetWithFormat GetBoundingBoxManipulationData GetDynamicHeadEditableMeshInactiveControls GetEditableCagingRelevancyMetrics GetEditableImageSize GetEditableMeshMaxNearbyVerticesCollisions GetEditableMeshSkinningTransferJointsInfo GetEditableMeshTriCount GetEditableMeshVertColors GetEditableMeshVerticesSimilarityRate GetEditableMeshVerts GetExpectedTposeRotation GetFacsDrivenJointNamesFromEditableMesh GetLayeredClothingPostDeformationSize GetLayeredClothingPostDeformationSizeAsync GetMaximalJointDistancesWithinFacs GetMeshDataBinaryString GetMeshVerts GetMinAndMaxMeshSizeAcrossAllFacs GetPropertyValue GetSerializedSizeExcludingCollisionAsync GetSkinnedJointNamesFromEditableMesh IsDeformedLayeredClothingOutOfRenderBounds IsEditableMeshNumCoplanarIntersectionsOverLimit RegisterAlternateMesh RegisterUGCValidationFunction ReportUGCValidationCounter ReportUGCValidationFailureTelemetry ReportUGCValidationTelemetry ResetCollisionFidelity ResetCollisionFidelityWithEditableMeshDataLua SetMeshIdBlocking ValidateDynamicHeadEditableMesh ValidateEditableMeshCageMeshIntersection ValidateEditableMeshCageUVCoincident ValidateEditableMeshCageUVTriangleArea ValidateEditableMeshFacialBounds ValidateEditableMeshFacialExpressiveness ValidateEditableMeshMisMatchUV ValidateEditableMeshOverlappingVertices ValidateEditableMeshTriangleArea ValidateEditableMeshUVDuplicates ValidateEditableMeshUVSpace ValidateEditableMeshUVValuesInReference ValidateEditableMeshUniqueUVCount ValidateEditableMeshVertColors ValidateHSRMeshIds ValidateLeaderSkinnedVertsNearCageIslands ValidatePartBBoxAfterFullFacs ValidatePropertiesSensible ValidateSkinnedEditableMesh" },
	{ "WorkspaceAnnotation", function() return Instance.new("WorkspaceAnnotation") end, "GetAbsolutePosition SetAdorneeOffsetFromAbsolutePosition" },
	{ "InsertService", function() return game:GetService("InsertService") end, "ApproveAssetId ApproveAssetVersionId CreateMeshPartAsync GetBaseCategories GetBaseSets GetCollection GetFreeDecals GetFreeDecalsAsync GetFreeModels GetFreeModelsAsync GetLatestAssetVersionAsync GetLocalFileContents GetUserCategories GetUserSets Insert LoadAsset LoadAssetVersion LoadAssetWithBytecodeAsync LoadAssetWithFormat LoadLocalAsset LoadPackageAssetAsync loadAsset" },
	{ "VoiceChatInternal", function() return game:GetService("VoiceChatInternal") end, "GetAndClearCallFailureMessage GetChannelId GetGroupId GetSessionId GetVoiceExperienceId IsContextVoiceEnabled LogPublisherWebRTCStats LogSubscriptionWebRTCStats SubscribeBlock SubscribeRetry SubscribeUnblock" },
}
for _, Row in Rows do
	Check(Row[1], Row[2], Row[3])
end
