// The only module that talks to Tauri (coding-standards section 10).
import { Channel, invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import type { ActionKind } from './generated/ActionKind';
import type { ActiveModules } from './generated/ActiveModules';
import type { ApiSendEventDto } from './generated/ApiSendEventDto';
import type { ApiSendRequestDto } from './generated/ApiSendRequestDto';
import type { FileFilterDto } from './generated/FileFilterDto';
import type { ApiCollectionIndexDto } from './generated/ApiCollectionIndexDto';
import type { ApiFolderIndexDto } from './generated/ApiFolderIndexDto';
import type { ApiRequestMetaDto } from './generated/ApiRequestMetaDto';
import type { ApiWorkspaceIndexDto } from './generated/ApiWorkspaceIndexDto';
import type { AppLogEntryDto } from './generated/AppLogEntryDto';
import type { EffectiveVarDto } from './generated/EffectiveVarDto';
import type { HistoryEntryDto as GeneratedHistoryEntryDto } from './generated/HistoryEntryDto';
import type { PurgeSummaryDto } from './generated/PurgeSummaryDto';
import type { HistorySearchDto } from './generated/HistorySearchDto';
import type { ImplicitHeaderDto } from './generated/ImplicitHeaderDto';
import type { ModulesStateDto } from './generated/ModulesStateDto';
import type { SpoolPageDto } from './generated/SpoolPageDto';
import type { WindowInfoDto } from './generated/WindowInfoDto';
import type { EditCommand } from './generated/EditCommand';
import type { EditResultDto } from './generated/EditResultDto';
import type { ErrorCode } from './generated/ErrorCode';
import type { IpcError } from './generated/IpcError';
import type { IssueCode } from './generated/IssueCode';
import type { Param } from './generated/Param';
import type { RecentEntryDto } from './generated/RecentEntryDto';
import type { ConsoleEntry } from './generated/ConsoleEntry';
import type { Evidence as GeneratedEvidence } from './generated/Evidence';
import type { NetworkFailure } from './generated/NetworkFailure';
import type { PauseReason } from './generated/PauseReason';
import type { RunControl } from './generated/RunControl';
import type { RunError } from './generated/RunError';
import type { RunEvent } from './generated/RunEvent';
import type { RunSelection } from './generated/RunSelection';
import type { RunStartedDto } from './generated/RunStartedDto';
import type { RunStatus } from './generated/RunStatus';
import type { StepResult } from './generated/StepResult';
import type { StepStatus } from './generated/StepStatus';
import type { StepDto } from './generated/StepDto';
import type { StepField } from './generated/StepField';
import type { TestDocDto } from './generated/TestDocDto';
import type { TestMeta } from './generated/TestMeta';
import type { TestSummaryDto } from './generated/TestSummaryDto';
import type { ValidationIssueDto } from './generated/ValidationIssueDto';
import type { WorkspaceChangedDto } from './generated/WorkspaceChangedDto';
import type { ScriptLocationDto } from './generated/ScriptLocationDto';
import type { WorkspaceInfoDto } from './generated/WorkspaceInfoDto';
import type { WorkspaceTrustDto } from './generated/WorkspaceTrustDto';
import type { BrowserDetectionDto } from './generated/BrowserDetectionDto';
import type { DetectedBrowserDto } from './generated/DetectedBrowserDto';
import type { ProfileDto } from './generated/ProfileDto';
import type { ViewportDto } from './generated/ViewportDto';
import type { GeolocationDto } from './generated/GeolocationDto';
import type { NamedProfileDto } from './generated/NamedProfileDto';
import type { ProfileListDto } from './generated/ProfileListDto';
import type { ProfileSaveDto } from './generated/ProfileSaveDto';
import type { ProfileIssue } from './generated/ProfileIssue';
import type { RunDetailDto } from './generated/RunDetailDto';
import type { RunTestDto } from './generated/RunTestDto';
import type { HistoryPageDto } from './generated/HistoryPageDto';
import type { HistoryCursorDto } from './generated/HistoryCursorDto';
import type { HistoryFilterDto } from './generated/HistoryFilterDto';
import type { RunSummaryDto } from './generated/RunSummaryDto';
import type { AppSettingsDto } from './generated/AppSettingsDto';
import type { ElementEntryDto } from './generated/ElementEntryDto';
import type { ElementUsageDto } from './generated/ElementUsageDto';
import type { LocatorTestResultDto } from './generated/LocatorTestResultDto';
import type { RecordControlDto } from './generated/RecordControlDto';
import type { RecorderDraftDto } from './generated/RecorderDraftDto';
import type { RecorderEventDto } from './generated/RecorderEventDto';
import type { SecretEntryDto } from './generated/SecretEntryDto';
import type { SecretListDto } from './generated/SecretListDto';
import type { EnvironmentDto } from './generated/EnvironmentDto';
import type { FfmpegStatusDto } from './generated/FfmpegStatusDto';
import type { LoginRateLimitDto } from './generated/LoginRateLimitDto';
import type { PruneReportDto } from './generated/PruneReportDto';
import type { SuiteDto } from './generated/SuiteDto';
import type { ElementHealthDto } from './generated/ElementHealthDto';
import type { HealProposalDto } from './generated/HealProposalDto';
import type { ImportCommitSummaryDto as GeneratedImportCommitSummaryDto } from './generated/ImportCommitSummaryDto';
import type { ImportPreviewDto as GeneratedImportPreviewDto } from './generated/ImportPreviewDto';
import type { SkippedStep } from './generated/SkippedStep';
import type { SnippetExport } from './generated/SnippetExport';
import type { ZipExportSummaryDto } from './generated/ZipExportSummaryDto';
import type { ZipImportSummaryDto } from './generated/ZipImportSummaryDto';
import type { ZipPreviewDto } from './generated/ZipPreviewDto';
import type { SuiteRunStartedDto } from './generated/SuiteRunStartedDto';
import type { UpdateInfoDto } from './generated/UpdateInfoDto';

export type VideoMode = 'off' | 'on-failure' | 'always';
export type ScreenshotMode = 'on-failure' | 'on-finish' | 'always';
export type ReportFormatDto = 'html' | 'junit' | 'json' | 'markdown';
export type NetworkRequestEntry = {
  method: string;
  url: string;
  resourceType?: string;
  status?: number;
  durationMs?: number;
  error?: string;
  failed: boolean;
};
export type HistoryEntryDto = GeneratedHistoryEntryDto & {
  verificationJson?: string | null;
};
export type Evidence = GeneratedEvidence & {
  pageTitle?: string | null;
  recentRequests?: NetworkRequestEntry[];
};
export type ImportPreviewDto = GeneratedImportPreviewDto & {
  elementCount: number;
  suiteCount: number;
  environmentCount: number;
  dataFileCount: number;
};
export type ImportCommitSummaryDto = GeneratedImportCommitSummaryDto & {
  writtenSuites: string[];
  writtenEnvironments: string[];
  writtenDataFiles: string[];
};
export type MigrationExportSummaryDto = {
  outDir: string;
  fileCount: number;
  skippedSteps: SkippedStep[];
  warnings: string[];
};
export type SideExportSummaryDto = {
  outPath: string;
  testCount: number;
  suiteCount: number;
  skippedSteps: SkippedStep[];
  warnings: string[];
};
export type ByteSpan = { start: number; end: number };
export type CstPathSegment =
  | { ObjectEntry: { index: number; key: string } }
  | { ArrayIndex: number };
export type CstPath = CstPathSegment[];
export type SpannedObjectEntry = {
  entry_span: ByteSpan;
  key_span: ByteSpan;
  raw_key: string;
  decoded_key: string;
  value: SpannedNode;
};
export type SpannedKind =
  | 'Null'
  | { Bool: boolean }
  | { Number: { raw: string } }
  | { String: { raw: string; decoded: string } }
  | { Placeholder: { raw: string; name: string } }
  | { RawFallback: { raw: string; depth: number } }
  | { Array: { items: SpannedNode[] } }
  | { Object: { entries: SpannedObjectEntry[] } };
export type SpannedNode = {
  span: ByteSpan;
  kind: SpannedKind;
};
export type CstFieldType =
  | 'String'
  | 'Number'
  | 'Boolean'
  | 'Null'
  | 'Object'
  | 'Array'
  | 'Placeholder';
export type CstValueInput =
  | 'Null'
  | { Bool: boolean }
  | { Number: { raw: string } }
  | { String: { decoded: string } }
  | { Placeholder: { raw: string } }
  | 'EmptyObject'
  | 'EmptyArray';
export type CstPatchOp =
  | { SetValue: { path: CstPath; value: CstValueInput } }
  | { RenameKey: { path: CstPath; new_key: string } }
  | { InsertObjectEntry: { parent: CstPath; index: number; key: string; value: CstValueInput } }
  | { InsertArrayItem: { parent: CstPath; index: number; value: CstValueInput } }
  | { DeleteEntry: { path: CstPath } }
  | { MoveEntry: { parent: CstPath; from_index: number; to_index: number } }
  | { ChangeType: { path: CstPath; target_type: CstFieldType; confirmed_lossy: boolean } };
export type JsonCstParseDto = {
  root: SpannedNode;
  duplicatePaths: CstPath[];
};
export type JsonCstPatchDto = {
  source: string;
  duplicatePaths: CstPath[];
};
export type JsonCstSearchDto = {
  matches: CstPath[];
};
export type JsonLenientNormalizeDto = {
  normalized: string;
  strippedComments: number;
  strippedTrailingCommas: number;
};
export type SignatureProfileSummaryDto = {
  id: string;
  name: string;
  description: string;
  algorithmKind: string;
};
export type SignatureProfilePageDto = {
  items: SignatureProfileSummaryDto[];
  nextCursor: string | null;
};
export type SignatureProfileDto = {
  schemaVersion: number;
  id: string;
  name: string;
  description?: string | null;
  spec: unknown;
};
export type SignatureProfileInputDto = {
  id: string;
  name: string;
  description?: string | null;
  spec: unknown;
};
export type SignatureSecretRefDto = {
  name: string;
  scope?: string | null;
};
export type SignatureKeyMetaDto = {
  secretRef: SignatureSecretRefDto;
  algorithm: string;
  sha256FingerprintHex: string;
};
export type SignaturePreviewRequestDto = {
  method: string;
  url: string;
  headers?: Array<[string, string]>;
  bodyJson?: string | null;
  bodyRaw?: string | null;
  envName?: string | null;
  variables?: Record<string, string>;
  profileId?: string | null;
  spec?: unknown | null;
  utcMillis?: number | null;
  confirmUnresolved?: boolean | null;
};
export type SignatureResolvedComponentDto = {
  index: number;
  label?: string | null;
  rawValue: string;
  transformedValue: string;
};
export type SignaturePreviewDto = {
  components: SignatureResolvedComponentDto[];
  signingString: string;
  hashedBody?: string | null;
  finalBody?: string | null;
  signature: string;
  placementsApplied: string[];
};
export type SignatureTemplateDto = {
  id: string;
  name: string;
  description: string;
  spec: unknown;
};
export type SelfTestVectorResultDto = {
  id: string;
  name: string;
  standard: string;
  passed: boolean;
  expected: string;
  actual: string;
  error?: string | null;
};
export type SignatureVerifyRequestDto = {
  method: string;
  url: string;
  headers: [string, string][];
  body: string;
  envName?: string | null;
  spec: unknown;
  expected: unknown;
  expectedTimestampHint?: string | null;
  utcMillis?: number | null;
};
export type VerificationReportDto = {
  verdict: 'match' | 'mismatch';
  mode: string;
  computedSignature: string;
  expectedSignature: string | null;
  computedSigningString: string;
  expectedSigningString: string | null;
  stringDiff: unknown | null;
  signatureDiff: unknown | null;
  componentDiffs: unknown[];
  clockSkew: { expectedRaw: string; actualRaw: string; deltaSeconds: number } | null;
  checklist: { kind: string; title: string; evidence: string }[];
};
export type SignatureProbeStartRequestDto = {
  method: string;
  url: string;
  headers: [string, string][];
  body: string;
  envName?: string | null;
  spec: unknown;
  expectedSignature: string;
  limit?: number | null;
  utcMillis?: number | null;
};
export type ProbeReportDto = {
  attempted: number;
  totalApplicable: number;
  limit: number;
  limitReached: boolean;
  cancelled: boolean;
  matches: {
    distance: number;
    differingDimensions: { dimension: string; baseline: string; matched: string }[];
  }[];
};
export type SignatureProbeEventDto =
  | { kind: 'progress'; probeId: string; attempted: number; total: number }
  | { kind: 'done'; probeId: string; report: ProbeReportDto }
  | { kind: 'error'; probeId: string; message: string };
export type VariationDimensionDocDto = {
  name: string;
  variants: string[];
  count: number;
  description: string;
};
export type ImportKind = 'side' | 'katalon' | 'selenium-py' | 'selenium-java';
export type SeleniumCodeLanguage = 'python' | 'java';
export type RunStartOpts = {
  environment?: string | null;
  dataPath?: string | null;
  recordVideo?: boolean;
  videoMode?: VideoMode;
  screenshotMode?: ScreenshotMode;
};

export type {
  ActionKind,
  ActiveModules,
  ApiSendEventDto,
  ApiSendRequestDto,
  FileFilterDto,
  ApiCollectionIndexDto,
  ApiFolderIndexDto,
  ApiRequestMetaDto,
  ApiWorkspaceIndexDto,
  AppLogEntryDto,
  EffectiveVarDto,
  PurgeSummaryDto,
  HistorySearchDto,
  ImplicitHeaderDto,
  ModulesStateDto,
  SpoolPageDto,
  WindowInfoDto,
  BrowserDetectionDto,
  DetectedBrowserDto,
  ProfileDto,
  ViewportDto,
  GeolocationDto,
  NamedProfileDto,
  ProfileListDto,
  ProfileSaveDto,
  ProfileIssue,
  RunSummaryDto,
  AppSettingsDto,
  ElementEntryDto,
  ElementUsageDto,
  EnvironmentDto,
  FfmpegStatusDto,
  LoginRateLimitDto,
  PruneReportDto,
  SuiteDto,
  SuiteRunStartedDto,
  LocatorTestResultDto,
  RecordControlDto,
  RecorderDraftDto,
  RecorderEventDto,
  SecretEntryDto,
  SecretListDto,
  UpdateInfoDto,
  HistoryFilterDto,
  HistoryCursorDto,
  HistoryPageDto,
  RunTestDto,
  RunDetailDto,

  EditCommand,
  EditResultDto,
  ConsoleEntry,
  ErrorCode,
  IpcError,
  NetworkFailure,
  IssueCode,
  Param,
  RecentEntryDto,
  PauseReason,
  RunControl,
  RunError,
  RunEvent,
  RunSelection,
  RunStartedDto,
  RunStatus,
  StepResult,
  StepStatus,
  StepDto,
  StepField,
  TestDocDto,
  TestMeta,
  TestSummaryDto,
  ValidationIssueDto,
  WorkspaceChangedDto,
  ScriptLocationDto,
  WorkspaceInfoDto,
  WorkspaceTrustDto,
  ElementHealthDto,
  HealProposalDto,
  SkippedStep,
  SnippetExport,
  ZipExportSummaryDto,
  ZipImportSummaryDto,
  ZipPreviewDto,
};

const isIpcError = (e: unknown): e is IpcError =>
  typeof e === 'object' && e !== null && 'code' in e && 'message' in e && typeof e.code === 'string' && typeof e.message === 'string';

export const normalize = (e: unknown): IpcError =>
  isIpcError(e) ? e : { code: 'INTERNAL', message: e instanceof Error ? e.message : String(e), details: null };

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(cmd, args);
  } catch (e) {
    throw normalize(e);
  }
}

export const pickFolder = () => call<string | null>('workspace_pick_folder');
export const createWorkspace = (path: string, name: string) => call<WorkspaceInfoDto>('workspace_create', { path, name });
export const openWorkspace = (path: string) => call<WorkspaceInfoDto>('workspace_open', { path });
export const listRecent = () => call<RecentEntryDto[]>('workspace_recent');
export const closeWorkspace = () => call<void>('workspace_close');
export const reloadFile = (path: string, discardEdits: boolean) => call<WorkspaceInfoDto>('file_reload', { path, discardEdits });
export const keepEdits = (path: string) => call<void>('file_keep_edits', { path });
export const listTests = () => call<TestSummaryDto[]>('test_list');
export const createTest = (name: string) => call<TestDocDto>('test_create', { name });
export const readTest = (path: string) => call<TestDocDto>('test_read', { path });
export const applyEdit = (path: string, command: EditCommand) => call<EditResultDto>('test_apply_edit', { path, command });
export const saveTest = (path: string) => call<TestDocDto>('test_save', { path });
export const validateTest = (path: string) => call<ValidationIssueDto[]>('test_validate', { path });
export const reloadTest = (path: string, discardEdits: boolean) => call<TestDocDto>('test_reload', { path, discardEdits });
export const keepTestEdits = (path: string) => call<void>('test_keep_edits', { path });
export const onWorkspaceChanged = (cb: (c: WorkspaceChangedDto) => void): Promise<() => void> =>
  listen<WorkspaceChangedDto>('workspace-changed', (e) => cb(e.payload));

/** `block` returns true to keep the window open. Both paths need `core:window:allow-destroy`. */
export const onWindowCloseRequested = (block: () => boolean): Promise<() => void> =>
  getCurrentWindow().onCloseRequested((e) => {
    if (block()) e.preventDefault();
  });

export const destroyWindow = (): Promise<void> => getCurrentWindow().destroy();

export const runStart = (
  path: string,
  selection: RunSelection,
  onEvent: (e: RunEvent) => void,
  opts?: RunStartOpts,
) => {
  const channel = new Channel<RunEvent>();
  channel.onmessage = onEvent;
  return call<RunStartedDto>('run_start', {
    path,
    selection,
    environment: opts?.environment ?? null,
    dataPath: opts?.dataPath ?? null,
    recordVideo: opts?.recordVideo ?? (opts?.videoMode !== undefined ? opts.videoMode !== 'off' : false),
    videoMode: opts?.videoMode ?? null,
    screenshotMode: opts?.screenshotMode ?? null,
    onEvent: channel,
  });
};
export const runControl = (runId: string, control: RunControl) => call<void>('run_control', { runId, control });

export const detectBrowsers = () => call<BrowserDetectionDto>('browser_detect');
export const listProfiles = () => call<ProfileListDto>('profile_list');
export const saveProfile = (name: string, profile: ProfileDto, makeDefault: boolean) =>
  call<ProfileSaveDto>('profile_save', { name, profile, makeDefault });

export const listHistory = (filter: HistoryFilterDto, cursor: HistoryCursorDto | null, limit?: number) =>
  call<HistoryPageDto>('history_list', { filter, cursor, limit: limit ?? null });
export const getRun = (runId: string) => call<RunDetailDto>('run_get', { runId });
export const deleteRun = (runId: string) => call<void>('run_delete', { runId });

export const listSecrets = () => call<SecretListDto>('secret_list');
export const setSecret = (name: string, value: string) =>
  call<SecretEntryDto>('secret_set', { name, value });
export const bindSecret = (name: string) => call<SecretEntryDto>('secret_bind', { name });
export const deleteSecret = (name: string, unbind: boolean) =>
  call<void>('secret_delete', { name, unbind });

export const listElements = () => call<ElementEntryDto[]>('element_list');
export const saveElement = (key: string, description: string | null, locatorsJson: string) =>
  call<ElementEntryDto>('element_save', { key, description, locatorsJson });
export const deleteElement = (key: string) => call<void>('element_delete', { key });
export const elementUsage = (key: string) => call<ElementUsageDto[]>('element_usage', { key });
export const testLocator = (locatorJson: string) =>
  call<LocatorTestResultDto>('locator_test', { locatorJson });
export const tryStep = (runId: string, stepJson: string) =>
  call<void>('try_step', { runId, stepJson });
export const replaceAndResume = (runId: string, stepJson: string) =>
  call<void>('run_replace_and_resume', { runId, stepJson });
export const startPicker = () => call<void>('picker_start');
export const stopPicker = () => call<void>('picker_stop');
export const recordStart = (url: string, onEvent: (e: RecorderEventDto) => void) => {
  const onEventChannel = new Channel<RecorderEventDto>();
  onEventChannel.onmessage = onEvent;
  return call<void>('record_start', { url, onEvent: onEventChannel });
};
export const recordControl = (control: RecordControlDto) =>
  call<void>('record_control', { control });
export const listDrafts = () => call<RecorderDraftDto[]>('draft_list');
export const commitDraft = (draftId: string, testName: string) =>
  call<TestDocDto>('draft_commit', { draftId, testName });
export const discardDraft = (draftId: string) => call<void>('draft_discard', { draftId });

export const appSettingsGet = () => call<AppSettingsDto>('app_settings_get');
export const appSettingsSetUpdateCheck = (enabled: boolean) =>
  call<void>('app_settings_set_update_check', { enabled });
export const updateCheck = (manual: boolean) => call<UpdateInfoDto | null>('update_check', { manual });
export const updateInstall = () => call<void>('update_install');

export const listEnvironments = () => call<EnvironmentDto[]>('env_list');
export const saveEnvironment = (env: EnvironmentDto) => call<EnvironmentDto>('env_save', { env });
export const deleteEnvironment = (name: string) => call<void>('env_delete', { name });
export const exportReport = (runId: string, format: ReportFormatDto, destPath?: string | null) =>
  call<string>('report_export', { runId, format, destPath: destPath ?? null });
export const pruneRetention = () => call<PruneReportDto>('retention_prune');
export const detectFfmpeg = () => call<FfmpegStatusDto>('ffmpeg_detect');
export const listSuites = () => call<SuiteDto[]>('suite_list');
export const saveSuite = (suite: SuiteDto) => call<SuiteDto>('suite_save', { suite });
export const deleteSuite = (name: string) => call<void>('suite_delete', { name });
export const suiteRunStart = (
  name: string,
  onEvent: (e: RunEvent) => void,
  opts?: {
    environment?: string | null;
    profile?: string | null;
    workers?: number | null;
    recordVideo?: boolean;
    videoMode?: VideoMode;
    screenshotMode?: ScreenshotMode;
  },
) => {
  const channel = new Channel<RunEvent>();
  channel.onmessage = onEvent;
  return call<SuiteRunStartedDto>('suite_run_start', {
    name,
    environment: opts?.environment ?? null,
    profile: opts?.profile ?? null,
    workers: opts?.workers ?? null,
    recordVideo: opts?.recordVideo ?? (opts?.videoMode !== undefined ? opts.videoMode !== 'off' : false),
    videoMode: opts?.videoMode ?? null,
    screenshotMode: opts?.screenshotMode ?? null,
    onEvent: channel,
  });
};
export const baselineAccept = (name: string, pngBase64: string) =>
  call<string>('baseline_accept', { name, pngBase64 });
export const healListProposals = (runId: string) =>
  call<HealProposalDto[]>('heal_list_proposals', { runId });
export const healAcceptPromotion = (elementKey: string, locatorJson: string) =>
  call<ElementEntryDto>('heal_accept_promotion', { elementKey, locatorJson });
export const locatorHealthList = (limit?: number) =>
  call<ElementHealthDto[]>('locator_health_list', { limit: limit ?? 50 });
export const importPreviewSide = (content: string, filePath?: string | null) =>
  call<ImportPreviewDto>('import_preview_side', { content, filePath: filePath ?? null });
export const importPreviewKatalon = (name: string, content: string) =>
  call<ImportPreviewDto>('import_preview_katalon', { name, content });
export const importPreviewKatalonFolder = (folderPath: string) =>
  call<ImportPreviewDto>('import_preview_katalon_folder', { folderPath });
export const importCommitKatalonFolder = (
  folderPath: string,
  overwrite: Record<string, boolean>,
) => call<ImportCommitSummaryDto>('import_commit_katalon_folder', { folderPath, overwrite });
export const importPreviewSeleniumCode = (
  language: SeleniumCodeLanguage,
  name: string,
  content: string,
  filePath?: string | null,
) =>
  call<ImportPreviewDto>('import_preview_selenium_code', {
    language,
    name,
    content,
    filePath: filePath ?? null,
  });
export const importCommit = (
  kind: ImportKind,
  name: string | null,
  content: string,
  overwrite: Record<string, boolean>,
  filePath?: string | null,
) =>
  call<ImportCommitSummaryDto>('import_commit', {
    kind,
    name,
    content,
    overwrite,
    filePath: filePath ?? null,
  });
export const exportKatalonProject = (destDir: string) =>
  call<MigrationExportSummaryDto>('export_katalon_project', { destDir });
export const exportSideFile = (destFile: string) =>
  call<SideExportSummaryDto>('export_side_file', { destFile });
export const exportSnippet = (testPath: string, language: 'playwright-ts' | 'selenium-py') =>
  call<SnippetExport>('export_snippet', { testPath, language });
export const workspaceExportZip = (outPath: string) =>
  call<ZipExportSummaryDto>('workspace_export_zip', { outPath });
export const workspacePreviewZip = (zipPath: string) =>
  call<ZipPreviewDto>('workspace_preview_zip', { zipPath });
export const workspaceImportZip = (zipPath: string, overwrite: Record<string, boolean>) =>
  call<ZipImportSummaryDto>('workspace_import_zip', { zipPath, overwrite });
export const workspaceTrustStatus = () => call<WorkspaceTrustDto>('workspace_trust_status');
export const workspaceTrustAccept = () => call<WorkspaceTrustDto>('workspace_trust_accept');

export const appModulesGet = () => call<ModulesStateDto>('app_modules_get');
export const appModulesSet = (modules: ActiveModules | null) =>
  call<ModulesStateDto>('app_modules_set', { modules });
export const apiSendStart = (
  req: ApiSendRequestDto,
  onEvent: (e: ApiSendEventDto) => void,
) => {
  const channel = new Channel<ApiSendEventDto>();
  channel.onmessage = onEvent;
  return call<string>('api_send_start', { req, onEvent: channel });
};
export const apiSendCancel = (sendId: string) =>
  call<boolean>('api_send_cancel', { sendId });
export const hostPickFile = (
  title?: string,
  filters?: FileFilterDto[],
) => call<string | null>('host_pick_file', { title: title ?? null, filters: filters ?? null });
export const hostSaveFile = (
  defaultName?: string,
  filters?: FileFilterDto[],
) => call<string | null>('host_save_file', { defaultName: defaultName ?? null, filters: filters ?? null });
export const hostClipboardWrite = (text: string) =>
  call<void>('host_clipboard_write', { text });
export const hostRevealInFolder = (relPath: string) =>
  call<void>('host_reveal_in_folder', { relPath });

export const apiSecretListNames = (env: string) =>
  call<string[]>('api_secret_list_names', { env });
export const apiSecretSet = (env: string, name: string, value: string) =>
  call<void>('api_secret_set', { env, name, value });
export const apiSecretDelete = (env: string, name: string) =>
  call<void>('api_secret_delete', { env, name });
export const apiSecretHas = (env: string, name: string) =>
  call<boolean>('api_secret_has', { env, name });
export const workspaceOpenNewWindow = (path?: string | null) =>
  call<WindowInfoDto>('workspace_open_new_window', { path: path ?? null });
export const workspaceListWindows = () =>
  call<WindowInfoDto[]>('workspace_list_windows');
export const apiResponseReadPage = (
  exchangeId: string,
  offset: number,
  length: number,
) => call<SpoolPageDto>('api_response_read_page', { exchangeId, offset, length });
export const apiResponseSaveToFile = (exchangeId: string, destPath: string) =>
  call<number>('api_response_save_to_file', { exchangeId, destPath });
export const apiImplicitHeadersPreview = (
  host: string,
  contentLength: number | null,
  userHeaders: Array<[string, string]>,
  overrides: Record<string, string>,
) =>
  call<ImplicitHeaderDto[]>('api_implicit_headers_preview', {
    host,
    contentLength,
    userHeaders,
    overrides,
  });

export const windowSetZoom = (factor: number) =>
  call<number>('window_set_zoom', { factor });
export const apiCollectionList = () =>
  call<ApiWorkspaceIndexDto>('api_collection_list');
export const apiHistorySearch = (query: HistorySearchDto) =>
  call<HistoryEntryDto[]>('api_history_search', { query });
export const apiHistoryPin = (id: string, pinned: boolean) =>
  call<void>('api_history_pin', { id, pinned });
export const apiHistoryDelete = (id: string) =>
  call<void>('api_history_delete', { id });
export const apiHistoryClear = (includePinned: boolean) =>
  call<number>('api_history_clear', { includePinned });
export const apiEnvEffectiveVars = (
  envName: string | null,
  collectionVars: Record<string, string>,
  folderVars: Array<Record<string, string>>,
) =>
  call<EffectiveVarDto[]>('api_env_effective_vars', {
    envName,
    collectionVars,
    folderVars,
  });
export const apiCopySecretWithAutoclear = (
  secretValue: string,
  clearAfterSecs?: number | null,
) =>
  call<number>('api_copy_secret_with_autoclear', {
    secretValue,
    clearAfterSecs: clearAfterSecs ?? null,
  });

export const appLogsRead = (limit?: number | null) =>
  call<AppLogEntryDto[]>('app_logs_read', { limit: limit ?? null });
export const appLogsClear = () => call<void>('app_logs_clear');
export const apiSecretMarkFromFinding = (
  env: string,
  secretName: string,
  secretValue: string,
  sourceText: string,
) =>
  call<string>('api_secret_mark_from_finding', {
    env,
    secretName,
    secretValue,
    sourceText,
  });
export const appShortcutsGet = () =>
  call<Record<string, string>>('app_shortcuts_get');
export const appShortcutsSet = (bindings: Record<string, string>) =>
  call<Record<string, string>>('app_shortcuts_set', { bindings });
export const appPurgeLocalData = (confirmPhrase: string) =>
  call<PurgeSummaryDto>('app_purge_local_data', { confirmPhrase });

export const apiJsonCstParse = (input: string, depthLimit?: number | null) =>
  call<JsonCstParseDto>('api_json_cst_parse', {
    input,
    depthLimit: depthLimit ?? null,
  });
export const apiJsonCstPatch = (source: string, op: CstPatchOp) =>
  call<JsonCstPatchDto>('api_json_cst_patch', { source, op });
export const apiJsonCstSearch = (input: string, query: string) =>
  call<JsonCstSearchDto>('api_json_cst_search', { input, query });
export const apiJsonLenientNormalize = (input: string) =>
  call<JsonLenientNormalizeDto>('api_json_lenient_normalize', { input });

export const signatureProfileList = (
  cursor?: string | null,
  limit?: number | null,
) =>
  call<SignatureProfilePageDto>('signature_profile_list', {
    cursor: cursor ?? null,
    limit: limit ?? null,
  });
export const signatureProfileGet = (id: string) =>
  call<SignatureProfileDto>('signature_profile_get', { id });
export const signatureProfileCreate = (profile: SignatureProfileInputDto) =>
  call<SignatureProfileDto>('signature_profile_create', { profile });
export const signatureProfileUpdate = (profile: SignatureProfileInputDto) =>
  call<SignatureProfileDto>('signature_profile_update', { profile });
export const signatureProfileDelete = (id: string) =>
  call<void>('signature_profile_delete', { id });
export const signatureKeyImport = (
  keyName: string,
  pemText: string,
  passphrase?: string | null,
) =>
  call<SignatureKeyMetaDto>('signature_key_import', {
    keyName,
    pemText,
    passphrase: passphrase ?? null,
  });
export const signatureKeyDelete = (keyName: string) =>
  call<void>('signature_key_delete', { keyName });
export const signaturePreview = (request: SignaturePreviewRequestDto) =>
  call<SignaturePreviewDto>('signature_preview', { request });
export const signatureTemplateList = () =>
  call<SignatureTemplateDto[]>('signature_template_list');
export const signatureSelfTest = () =>
  call<SelfTestVectorResultDto[]>('signature_self_test');
export const signatureVerify = (request: SignatureVerifyRequestDto) =>
  call<VerificationReportDto>('signature_verify', { request });
export const signatureProbeStart = (
  request: SignatureProbeStartRequestDto,
  onEvent: (ev: SignatureProbeEventDto) => void,
) => {
  const channel = new Channel<SignatureProbeEventDto>();
  channel.onmessage = onEvent;
  return call<string>('signature_probe_start', { request, onEvent: channel });
};
export const signatureProbeCancel = (probeId: string) =>
  call<boolean>('signature_probe_cancel', { probeId });
export const signatureDiffCopyText = (
  report: unknown,
  probe?: unknown | null,
) =>
  call<string>('signature_diff_copy_text', {
    report,
    probe: probe ?? null,
  });
export const signatureVariationMatrixDocs = () =>
  call<VariationDimensionDocDto[]>('signature_variation_matrix_docs');
export const signatureProbeLimitGet = () =>
  call<number>('signature_probe_limit_get');
export const signatureProbeLimitSet = (limit: number) =>
  call<number>('signature_probe_limit_set', { limit });
export const apiHistoryAttachVerification = (
  historyId: string,
  verificationJson: string,
) =>
  call<boolean>('api_history_attach_verification', {
    historyId,
    verificationJson,
  });
