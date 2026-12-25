<!--
	关于页面 / About Page

	显示版本信息、项目链接、贡献者列表与「上游更新信息」（自定义：仅展示信息）。
	更新策略（自定义）：保留获取上游 Release 信息（新版本号、日期、更新日志），
	但禁用应用内下载与安装——不再调用 apply_update_cmd / updater，发现新版本时
	只提供「前往 GitHub 下载」的外链，由用户手动下载新版本。
	贡献者列表直接调 GitHub API。

	Displays version info, links, contributors and upstream update *information*
	(custom: info only).
	Update policy (custom): upstream release info (new version, date, changelog)
	is still fetched and shown, but in-app download/install is disabled — no
	apply_update_cmd / updater is invoked; when a new version is found only an
	external "Download from GitHub" link is offered for manual download.
	Contributors are fetched directly from the GitHub API.
-->
<script setup lang="ts">
import { ref, computed, onMounted, watch } from "vue";
import { useI18n } from "vue-i18n";
import { marked } from "marked";
import { getVersion } from "@tauri-apps/api/app";
import { invoke } from "@tauri-apps/api/core";
import {
	Bug,
	ExternalLink,
	Scale,
	Users,
	Link,
	RefreshCw,
	ChevronDown,
	ChevronUp,
	Download,
	Send,
	Wrench,
} from "@lucide/vue";
import { Button } from "@/components/ui/button";

const { t } = useI18n();

const appName = "StripchatRecorder";
const owner = "ChanTrail";
const repo = "StripchatRecorder";
const repoUrl = `https://github.com/${owner}/${repo}`;
const bugsUrl = `${repoUrl}/issues/new`;
const contributorsUrl = `${repoUrl}/graphs/contributors`;
/** Telegram 频道链接 / Telegram channel link */
const tgUrl = "https://t.me/+HzvDUiJ9ewRlMDk1";
/** FFmpeg 构建项目地址 / FFmpeg builds project URL */
const ffmpegBuildsUrl = "https://github.com/ChanTrail/FFmpeg-Builds-Full";
const currentYear = new Date().getFullYear();

// ── GitHub API 贡献者类型 ─────────────────────────────────────────────────
interface GhContributor {
	login: string;
	avatar_url: string;
	html_url: string;
	contributions: number;
}

// ── 更新信息状态（自定义：仅展示上游更新信息，不提供应用内安装）──────────
// Update info state (custom: upstream release info only, no in-app install)

/** 更新元数据：版本/日期/更新日志；null = 无更新或尚未检查 / Update metadata: version/date/changelog; null = no update or not yet checked */
const updateMeta = ref<{
	version: string;
	date: number | null;
	body: string | null;
} | null>(null);
/** 检查进行中 / Check in flight */
const updateChecking = ref(false);
/** 检查失败 / Check failed */
const updateCheckError = ref(false);
const changelogExpanded = ref(false);

/**
 * 规范化检查更新响应里的日期为 unix 秒数：
 * 安装版返回 unix 秒数（number），便携版返回 ISO 8601 字符串。
 * Normalize the date in check responses to unix seconds: installed builds
 * return unix seconds (number), portable builds return an ISO 8601 string.
 *
 * Params：
 * - `d` (`number | string | null | undefined`)：后端原始日期值 / Raw date value from the backend
 */
function normalizeUpdateDate(d: number | string | null | undefined): number | null {
	if (typeof d === "number") return d;
	if (typeof d === "string") {
		const ms = Date.parse(d);
		return Number.isNaN(ms) ? null : Math.floor(ms / 1000);
	}
	return null;
}

/** 是否有可用更新（元数据存在即算）/ Whether an update is available (metadata presence alone) */
const hasUpdate = computed(() => updateMeta.value !== null);

/**
 * 新版本对应的 GitHub Release 页面地址（精确到具体 tag，无版本号时回退 Releases 列表）。
 * 应用内更新已禁用，发现新版本后由用户点击该链接前往 GitHub 手动下载。
 * GitHub release page URL for the new version (specific tag when known,
 * falling back to the releases list). In-app updates are disabled, so the user
 * follows this link to download manually from GitHub.
 */
const releasePageUrl = computed(() =>
	updateMeta.value?.version
		? `${repoUrl}/releases/tag/v${updateMeta.value.version}`
		: `${repoUrl}/releases`,
);

/** 展开的更新日志是否实际可见（驱动加宽布局）/ Whether the expanded changelog is actually shown (drives the widened layout) */
const changelogVisible = computed(() => changelogExpanded.value && !!updateMeta.value?.body);

/**
 * 切换更新日志展开态。
 * 布局为纯流内两栏（左 1/3 logo / 右 2/3 内容），展开收起只改变右栏内容
 * 高度，卡片内 grid-rows 过渡负责平滑——无需旧版 fixed/grid 布局那套
 * FLIP 位移补偿。
 * Toggles the changelog. The layout is plain in-flow two-column (left 1/3 logo,
 * right 2/3 content); expanding only changes the right column's height and the
 * card's inner grid-rows transition handles the smoothing — no need for the
 * FLIP compensation the old fixed/grid layout required.
 */
function toggleChangelog() {
	changelogExpanded.value = !changelogExpanded.value;
}

// ── 开发模式测试开关（点版本号 5 次激活）/ Dev-mode test toggle (tap version 5×) ──
/** 点击版本号 5 次激活，强制以 allowDowngrades 模式检查更新，便于测试更新 UI */
const forceShowUpdate = ref(false);

// 开关变化即自动重查：desktop 的 force 语义在后端（跳过版本比较），
// 仅置标志位不会产生任何效果——用户不该被要求再手动点一次「检查更新」。
// Re-check automatically whenever the toggle changes: desktop's force
// semantics live in the backend (version-comparison skip), so flipping the
// flag alone does nothing — the user should not have to click "check" again
// manually.
watch(forceShowUpdate, () => {
	checkForUpdate();
});
let tapCount = 0;
let tapTimer: ReturnType<typeof setTimeout> | null = null;
function onVersionTap() {
	tapCount++;
	if (tapTimer) clearTimeout(tapTimer);
	tapTimer = setTimeout(() => {
		tapCount = 0;
	}, 1500);
	if (tapCount >= 5) {
		forceShowUpdate.value = !forceShowUpdate.value;
		tapCount = 0;
	}
}

// ── 贡献者 / Contributors ─────────────────────────────────────────────────
const contributors = ref<GhContributor[]>([]);
const contributorsLoading = ref(true);
const contributorsError = ref(false);
const licenseName = ref<string | null>(null);

const GH_API = `https://api.github.com/repos/${owner}/${repo}`;

async function fetchContributors() {
	contributorsLoading.value = true;
	contributorsError.value = false;
	try {
		const res = await fetch(`${GH_API}/contributors?per_page=20&anon=false`, {
			headers: { Accept: "application/vnd.github+json" },
		});
		if (!res.ok) throw new Error(`${res.status}`);
		contributors.value = (await res.json()) as GhContributor[];
	} catch {
		contributorsError.value = true;
	} finally {
		contributorsLoading.value = false;
	}
}

async function fetchLicense() {
	try {
		const res = await fetch(`${GH_API}/license`, {
			headers: { Accept: "application/vnd.github+json" },
		});
		if (!res.ok) return;
		const data = (await res.json()) as { license: { spdx_id: string; name: string } };
		licenseName.value = data.license?.spdx_id ?? data.license?.name ?? null;
	} catch {
		// 静默失败
	}
}

// ── 版本号 / App version ──────────────────────────────────────────────────
const appVersion = ref("—");

/** 拆分版本号的预发布后缀（如 -beta），用于徽章展示 / Splits the prerelease suffix (e.g. -beta) off the version for badge display */
const versionParts = computed(() => {
	const [base, ...rest] = appVersion.value.split("-");
	return { base, suffix: rest.join("-") };
});

/** 将 changelog body Markdown 转为 HTML，供 v-html 渲染 */
const changelogHtml = computed(() => {
	const body = updateMeta.value?.body;
	if (!body) return null;
	return marked(body) as string;
});

// ── 更新操作 / Update actions ─────────────────────────────────────────────

/**
 * 检查更新：调用后端 check_for_updates_cmd，
 * 根据设置中的 check_prerelease（beta 版强制开启）决定检查正式版还是 beta 版。
 * 强制模式（点版本号 5 次激活）下允许降级检查，便于测试 UI。
 *
 * Check for updates via backend check_for_updates_cmd.
 * Respects check_prerelease setting (forced on for beta builds).
 */
async function checkForUpdate() {
	updateChecking.value = true;
	updateCheckError.value = false;
	changelogExpanded.value = false;
	try {
		const result = await invoke<{
			available: boolean;
			version?: string;
			/** 安装版为 unix 秒数，便携版为 ISO 8601 字符串 / unix seconds on installed builds, ISO 8601 string on portable */
			date?: number | string | null;
			body?: string | null;
		}>("check_for_updates_cmd", {
			// 强制模式下跳过版本比较，远端有 release 即视为可更新 / In force mode the backend skips version comparison — any remote release counts
			force: forceShowUpdate.value,
		});
		if (result.available && result.version) {
			updateMeta.value = {
				version: result.version,
				date: normalizeUpdateDate(result.date),
				body: result.body ?? null,
			};
		} else {
			updateMeta.value = null;
		}
	} catch {
		updateCheckError.value = true;
	} finally {
		updateChecking.value = false;
	}
}

onMounted(() => {
	// 挂载即自动检查上游更新信息（仅展示，不提供应用内安装）/
	// Auto-fetch upstream update info on mount (display only, no in-app install)
	checkForUpdate();
	fetchContributors();
	fetchLicense();
	getVersion()
		.then((v) => {
			appVersion.value = v;
		})
		.catch(() => {});
});
</script>

<template>
	<div class="flex flex-col min-h-full items-center">
		<header class="w-full bg-background sticky top-0 z-20 px-6 border-b shrink-0 pt-6 pb-3">
			<h1 class="text-xl font-bold mb-0.5">{{ t("about.title") }}</h1>
			<p class="text-sm text-muted-foreground h-5"></p>
		</header>

		<!-- 主体两栏版心：w-4/5 居中于页面（根容器 items-center），内部左 1/4 logo / 右侧内容。桌面端两栏均为 sticky 自撑高栏——内容不足一屏时各自垂直居中、不随滚动；展开更新日志后右栏被内容撑高、min-h 不再约束，长内容可正常滚动阅读而 logo 保持视口内居中。移动端纵向堆叠 logo 居顶。sticky 的 top/min-height 扣除 header 实测高（标题 text-xl 28px + mb-0.5 2px + 占位行 h-5 20px + pt-6 24px + pb-3 12px + border 1px ≈ 87px）/ Two-column body centered as a measure: w-4/5 centered on the page (via the root containers items-center), with a 1/4 logo pane on the left and content on the right. On desktop both columns are sticky full-height panes — sub-viewport content centers vertically in each and does not scroll; once the expanded changelog stretches the right column beyond min-h, the long content scrolls normally while the logo stays centered in the viewport. On mobile everything stacks with the logo on top. The sticky top/min-height subtracts the headers measured height (28px title + 2px margin + 20px placeholder line + 24px pt + 12px pb + 1px border ≈ 87px) -->
		<div class="w-4/5 flex flex-col md:flex-row flex-1">
			<!-- 左栏：logo 区占主体 1/4 宽，图标+标题+版本在其中居中；内容恒定矮小故用固定高 md:h / Left column: the logo pane takes 1/4 of the body width with the icon, title and version centered inside; its content is constantly short, hence the fixed md:h -->
			<div
				class="md:w-1/4 shrink-0 flex flex-col items-center justify-center gap-4 px-6 py-12 md:self-start md:sticky md:top-[87px] md:h-[calc(100svh-87px)]"
			>
				<img
					src="/icon.png"
					:alt="appName"
					class="w-24 h-24 rounded-2xl shadow-lg select-none transition-transform duration-300 hover:scale-105"
				/>
				<div class="text-center">
					<h2 class="text-2xl font-bold">{{ appName }}</h2>
					<p
						class="text-sm text-muted-foreground mt-1 cursor-default select-none flex items-center justify-center gap-1.5"
						@click="onVersionTap"
					>
						{{ t("about.version") }} {{ versionParts.base }}
						<span
							v-if="versionParts.suffix"
							class="px-1.5 py-px rounded-md text-[10px] font-semibold uppercase tracking-wide bg-amber-500/15 text-amber-600 dark:text-amber-400 border border-amber-500/30"
							>{{ versionParts.suffix }}</span
						>
					</p>
					<p class="text-xs text-muted-foreground mt-0.5">
						{{ t("about.copyright") }} © {{ currentYear }} ChanTrail
					</p>
					<!-- 测试模式激活时显示 / Shown when force-update test mode is active -->
					<button
						v-if="forceShowUpdate"
						class="mt-2 text-xs px-2 py-0.5 rounded border border-dashed border-green-500 text-green-600 dark:text-green-400"
						@click="forceShowUpdate = false"
					>
						✓ force update · click to disable
					</button>
				</div>
			</div>

			<!-- 右栏：版本更新区+链接区。与左栏同款 sticky 居中——收起态（不足一屏）视觉等同固定高居中、左右对称不随滚动；md:min-h 而非 md:h 是刻意的工程修正：展开更新日志后内容远超一屏，固定高会把溢出部分锁死在视口外永远无法滚动阅读，min-h 则让容器被内容撑开、长内容正常滚动 / Right column: updates and links sections. Same sticky centering as the logo pane — in the collapsed state (sub-viewport) it visually equals fixed-height centering, symmetric with the logo and scroll-free; md:min-h instead of md:h is a deliberate engineering fix: with the changelog expanded the content far exceeds one screen, and a fixed height would lock the overflow outside the viewport with no way to scroll to it, while min-h lets the container stretch so long content scrolls normally -->
			<div
				class="w-full flex flex-col items-center justify-center gap-4 px-6 py-12 md:self-start md:sticky md:top-[87px] md:min-h-[calc(100svh-87px)]"
			>
				<!-- ── 链接区：视觉排在版本更新之后 / Links section — visually ordered after the updates section ── -->
				<div class="flex flex-col gap-2 order-2 w-full max-w-[52rem] mx-auto">
					<p
						class="text-xs font-semibold uppercase tracking-widest text-muted-foreground mb-1"
					>
						{{ t("about.links") }}
					</p>

					<a
						:href="repoUrl"
						target="_blank"
						rel="noopener noreferrer"
						class="flex items-center justify-between gap-3 rounded-lg border px-4 py-3 text-sm hover:bg-muted/50 transition-colors"
					>
						<div class="flex items-center gap-2.5">
							<Link class="size-4 shrink-0 text-muted-foreground" />
							<span>{{ t("about.github") }}</span>
						</div>
						<ExternalLink class="size-3.5 text-muted-foreground shrink-0" />
					</a>

					<a
						:href="ffmpegBuildsUrl"
						target="_blank"
						rel="noopener noreferrer"
						class="flex items-center justify-between gap-3 rounded-lg border px-4 py-3 text-sm hover:bg-muted/50 transition-colors"
					>
						<div class="flex items-center gap-2.5">
							<Wrench class="size-4 shrink-0 text-muted-foreground" />
							<span>{{ t("about.ffmpegBuilds") }}</span>
						</div>
						<ExternalLink class="size-3.5 text-muted-foreground shrink-0" />
					</a>

					<a
						:href="`${repoUrl}/blob/main/LICENSE`"
						target="_blank"
						rel="noopener noreferrer"
						class="flex items-center justify-between gap-3 rounded-lg border px-4 py-3 text-sm hover:bg-muted/50 transition-colors"
					>
						<div class="flex items-center gap-2.5">
							<Scale class="size-4 shrink-0 text-muted-foreground" />
							<span>{{ t("about.license") }}</span>
						</div>
						<span class="text-xs text-muted-foreground">
							{{ licenseName ?? t("about.licenseValue") }}
						</span>
					</a>

					<div class="rounded-lg border px-4 py-3 flex flex-col gap-3">
						<a
							:href="contributorsUrl"
							target="_blank"
							rel="noopener noreferrer"
							class="flex items-center justify-between gap-3 text-sm hover:text-foreground transition-colors"
						>
							<div class="flex items-center gap-2.5">
								<Users class="size-4 shrink-0 text-muted-foreground" />
								<span>{{ t("about.contributors") }}</span>
							</div>
							<ExternalLink class="size-3.5 text-muted-foreground shrink-0" />
						</a>
						<div v-if="contributorsLoading" class="flex gap-2 flex-wrap">
							<div
								v-for="i in 5"
								:key="i"
								class="w-8 h-8 rounded-full bg-muted animate-pulse"
							/>
						</div>
						<div v-else-if="contributorsError" class="text-xs text-muted-foreground">
							{{ t("about.contributorsFailed") }}
						</div>
						<div v-else class="flex gap-1.5 flex-wrap">
							<a
								v-for="c in contributors"
								:key="c.login"
								:href="c.html_url"
								target="_blank"
								rel="noopener noreferrer"
								:title="`${c.login} (${c.contributions})`"
								class="block rounded-full ring-2 ring-transparent hover:ring-ring transition-all"
							>
								<img
									:src="c.avatar_url"
									:alt="c.login"
									class="w-8 h-8 rounded-full"
									loading="lazy"
								/>
							</a>
						</div>
					</div>

					<a
						:href="bugsUrl"
						target="_blank"
						rel="noopener noreferrer"
						class="flex items-center justify-between gap-3 rounded-lg border px-4 py-3 text-sm hover:bg-muted/50 transition-colors"
					>
						<div class="flex items-center gap-2.5">
							<Bug class="size-4 shrink-0 text-muted-foreground" />
							<span>{{ t("about.reportBug") }}</span>
						</div>
						<ExternalLink class="size-3.5 text-muted-foreground shrink-0" />
					</a>

					<a
						:href="tgUrl"
						target="_blank"
						rel="noopener noreferrer"
						class="flex items-center justify-between gap-3 rounded-lg border px-4 py-3 text-sm hover:bg-muted/50 transition-colors"
					>
						<div class="flex items-center gap-2.5">
							<Send class="size-4 shrink-0 text-muted-foreground" />
							<span>{{ t("about.telegram") }}</span>
						</div>
						<ExternalLink class="size-3.5 text-muted-foreground shrink-0" />
					</a>
				</div>

				<!-- ── 版本更新区：视觉排在首位 / Updates section — visually ordered first ── -->
				<div class="flex flex-col gap-2 order-1 w-full max-w-[52rem] mx-auto">
					<p
						class="text-xs font-semibold uppercase tracking-widest text-muted-foreground mb-1"
					>
						{{ t("about.updates") }}
					</p>

					<div class="rounded-lg border overflow-hidden">
						<!-- 检查中 / Checking -->
						<div
							v-if="updateChecking"
							class="flex items-center gap-2 px-4 py-3 text-sm text-muted-foreground"
						>
							<RefreshCw class="size-4 animate-spin shrink-0" />
							<span>{{ t("about.updateChecking") }}</span>
						</div>

						<!-- 检查失败 / Check failed -->
						<div
							v-else-if="updateCheckError"
							class="flex items-center justify-between gap-3 px-4 py-3"
						>
							<span class="text-sm text-muted-foreground">{{
								t("about.updateFailed")
							}}</span>
							<Button variant="outline" size="sm" @click="checkForUpdate">
								<RefreshCw class="size-3.5 mr-1.5" />
								{{ t("about.updateRetry") }}
							</Button>
						</div>

						<!-- 已加载（有/无更新共用头部行结构，与 server 前端一致）/
						Loaded (the header row structure is shared whether or not an
						update exists, consistent with the server frontend) -->
						<template v-else>
							<!-- 头部行：移动端有更新时纵向排列，md+ 恢复横向（对齐 server）/
							Header row: stacked vertically on mobile when an update is
							available; horizontal on md+ (aligned with the server) -->
							<div
								class="flex gap-3 px-4 py-3"
								:class="
									hasUpdate
										? 'flex-col md:flex-row md:items-center md:justify-between'
										: 'items-center justify-between'
								"
							>
								<template v-if="hasUpdate && updateMeta">
									<div class="flex flex-col gap-0.5">
										<span class="text-sm font-medium text-foreground">
											{{
												t("about.updateAvailable", {
													version: updateMeta.version,
												})
											}}
										</span>
										<span
											v-if="updateMeta.date"
											class="text-xs text-muted-foreground"
										>
											{{
												new Date(
													updateMeta.date * 1000,
												).toLocaleDateString()
											}}
										</span>
									</div>
								</template>
								<template v-else>
									<span class="text-sm text-muted-foreground">{{
										t("about.updateNone")
									}}</span>
								</template>

								<!-- 按钮区：移动端有更新时纵向整宽堆叠，md+ 横向（对齐 server）/
								Buttons: stacked full-width on mobile with an update pending,
								horizontal on md+ (aligned with the server) -->
								<div
									class="flex gap-2 shrink-0"
									:class="
										hasUpdate
											? 'flex-col md:flex-row md:items-center'
											: 'items-center'
									"
								>
									<!-- 展开更新日志 / Expand changelog -->
									<Button
										v-if="updateMeta?.body"
										variant="ghost"
										size="sm"
										class="text-muted-foreground"
										@click="toggleChangelog"
									>
										<component
											:is="changelogExpanded ? ChevronUp : ChevronDown"
											class="size-3.5 mr-1"
										/>
										{{ t("about.changelog") }}
									</Button>

									<!-- 有新版本：仅提供 GitHub 手动下载入口（应用内更新已禁用）/
									Update available: manual GitHub download link only (in-app updates disabled) -->
									<a v-if="hasUpdate" :href="releasePageUrl" target="_blank" rel="noopener noreferrer">
										<Button variant="outline" size="sm">
											<Download class="size-3.5 mr-1.5" />
											{{ t("about.updateManual") }}
										</Button>
									</a>

									<!-- 检查更新 / 刷新：有新版本时仅显示图标 /
									Check / refresh: icon-only while an update is shown -->
									<Button
										variant="outline"
										size="sm"
										:aria-label="t('about.updateCheck')"
										:title="t('about.updateCheck')"
										@click="checkForUpdate"
									>
										<RefreshCw class="size-3.5" />
										<span v-if="!hasUpdate" class="ml-1.5">{{ t("about.updateCheck") }}</span>
									</Button>
								</div>
								</div>

								<!-- 应用内更新已禁用提示 / Notice that in-app updates are disabled -->
								<p v-if="hasUpdate" class="border-t px-4 py-2 text-xs text-muted-foreground">
									{{ t("about.updateDisabled") }}
								</p>

								<!-- 更新日志：grid-rows 0fr→1fr 高度过渡（展开/收起）/
								Changelog: grid-rows 0fr→1fr height transition -->
								<div
									class="grid transition-[grid-template-rows] duration-700 ease-in-out"
									:class="changelogVisible ? 'grid-rows-[1fr]' : 'grid-rows-[0fr]'"
								>
								<div class="overflow-hidden min-h-0">
									<div v-if="updateMeta?.body" class="border-t px-4 py-3">
										<div
											class="text-xs leading-relaxed overflow-x-hidden [&_h1]:text-sm [&_h1]:font-bold [&_h1]:mt-3 [&_h1]:mb-1.5 [&_h2]:text-sm [&_h2]:font-semibold [&_h2]:mt-3 [&_h2]:mb-1.5 [&_h3]:text-xs [&_h3]:font-semibold [&_h3]:mt-2 [&_h3]:mb-1 [&_p]:my-1.5 [&_p]:text-muted-foreground [&_ul]:my-1.5 [&_ul]:pl-4 [&_ul]:list-disc [&_ol]:my-1.5 [&_ol]:pl-4 [&_ol]:list-decimal [&_li]:my-0.5 [&_li]:text-muted-foreground [&_code]:bg-muted [&_code]:px-1 [&_code]:rounded [&_code]:text-xs [&_code]:font-mono [&_pre]:bg-muted [&_pre]:p-2 [&_pre]:rounded [&_pre]:overflow-x-auto [&_pre]:my-1.5 [&_a]:text-primary [&_a]:underline [&_a]:underline-offset-2 [&_hr]:border-border [&_hr]:my-2 [&_table]:my-1.5 [&_table]:block [&_table]:overflow-x-auto [&_table]:border-spacing-0 [&_th]:px-2 [&_th]:py-1 [&_th]:text-left [&_th]:font-semibold [&_th]:text-foreground [&_th]:border-b [&_th]:border-border [&_th]:whitespace-nowrap [&_td]:px-2 [&_td]:py-1 [&_td]:align-top [&_td]:text-muted-foreground [&_td_a]:whitespace-nowrap [&_td_code]:whitespace-nowrap [&_img]:max-w-full [&>*:first-child]:mt-0"
											v-html="changelogHtml"
										/>
										<a
											:href="releasePageUrl"
											target="_blank"
											rel="noopener noreferrer"
											class="mt-2 text-xs flex items-center gap-1 text-muted-foreground hover:text-foreground transition-colors"
										>
											{{ t("about.viewOnGitHub") }}
											<ExternalLink class="size-3 shrink-0" />
										</a>
									</div>
								</div>
							</div>
						</template>
					</div>
				</div>
			</div>
		</div>
	</div>
</template>
