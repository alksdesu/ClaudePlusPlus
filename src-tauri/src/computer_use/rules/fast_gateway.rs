use super::{only, regex, splice, OnceLock, Regex};
use anyhow::{ensure, Context, Result};

rule!(
    provider,
    r"(?P<host>[\w$]+\.[\w$]+\(\))\.getProvider\(\)\?\.takesStreamedToolInput&&\((?P<env>[\w$]+)\.CLAUDE_CODE_ENABLE_FINE_GRAINED_TOOL_STREAMING"
);

rule!(
    resolved_env,
    concat!(
        r"return (?P<env>[\w$]+)\.CLAUDE_CODE_HOST_SESSION_ID=[\w$]+,delete (?P<clean>[\w$]+)\[[\w$]+\.[\w$]+\],",
        r"\{env:(?P<returned>[\w$]+),secrets:[\w$]+,epochAtStart:[\w$]+,identityAtIssue:[\w$]+,startedFor:[\w$]+,",
        r"orgSignIn:[\w$]+,hostAuthoredEnvKeys:(?P<keys>[\w$]+),credentialEnvKeys:[\w$]+,laidByCredential:Object\.keys\("
    )
);

rule!(
    preference,
    r#"(?P<read>[\w$]+\.[\w$]+\("epitaxyPrefs"\));return\{\.\.\.[\w$]+,enabledMcpTools:"#
);

rule!(
    settings_layers,
    r"\[\.\.\.await (?P<layers>[\w$]+)\.settingsLayers\([\w$]+\?void 0:[\w$]+\),\.\.\.[\w$]+\]\.some\(\([\w$]+=>[\w$]+\.settings\?\.fastModePerSessionOptIn"
);

rule!(
    start_choice,
    concat!(
        r#"\.sessionSettings\},(?P<filtered>[\w$]+)=[\w$]+\.[\w$]+\([\w$]+,(?P<launcher>[\w$]+)\?"host_launcher":"#,
        r#"(?P<restricted>[\w$]+)\?"restricted_program":void 0\),(?P<choice>[\w$]+)=(?P<input>[\w$]+)\.fastMode\?\?(?P<session>[\w$]+)\?\.fastModePressed"#,
        r#"(?P<added>\?\?\([^;]{1,1500}?\))?,"#,
        r"(?:[\w$]+=[\w$]+=>\{let [\w$]+=this\.deps\.held\([\w$]+\),[\w$]+=[\w$]+&&this\.deps\.emitHostNoticeRow\([\w$]+,[\w$]+\);",
        r"return [\w$]+&&\([\w$]+\.toldOnceRowUuids\?\?=\[\]\)\.push\([\w$]+\),[\w$]+!==void 0\},)?",
        r#"[\w$]+=\{cwd:(?P<cwd>[\w$]+),model:(?P<model>![\w$]+&&(?P<input2>[\w$]+)\.model\|\|[\w$]+\.send\|\|"default"),"#,
        r#"[^;]{0,210}?managedSettings:(?P<managed>[\w$]+\.settings),settings:\{\.\.\.(?P<filtered2>[\w$]+),"#,
        r#"[^;]{0,100}?\.\.\.(?P<choice2>[\w$]+)!==void 0&&\{fastMode:(?P<choice3>[\w$]+)\},"#,
        r#"[^;]{0,340}?cliRunsOnThisHost:(?P<remote>[\w$]+)===void 0,(?:handOver:[\w$]+,)?spawnEnv:(?P<env>[\w$]+),surface:"code""#
    )
);

const ORG: &str = "CLAUDE_CODE_SKIP_FAST_MODE_ORG_CHECK";
const NETWORK: &str = "CLAUDE_CODE_SKIP_FAST_MODE_NETWORK_ERRORS";
type Edit = (usize, usize, String);

rule!(
    acknowledgement,
    concat!(
        r"function (?P<update>[\w$]+)\((?P<session>[\w$]+),(?P<on>[\w$]+)\)\{",
        r"let\{fastModeState:[\w$]+,fastModeDisabledReason:[\w$]+\}=(?P<s2>[\w$]+);return (?P<on2>[\w$]+)\?",
        r#"\([^;]{1,255}?\.fastModeDisabledReason==="sdk_opt_in_required"&&\((?P<s3>[\w$]+)\.fastModeDisabledReason=void 0(?P<end>\))"#,
        r"(?P<added>,[^;]{1,480}?)?\):\((?P<s4>[\w$]+)\.fastModeBeforeOff\?\?=",
    )
);

rule!(
    user_choice,
    concat!(
        r#"(?:(?:async setFastMode\((?P<id>[\w$]+),(?P<on>[\w$]+),(?P<source>[\w$]+)="user"\)\{let (?P<original>[\w$]+)=this\.sessions\.get\((?P<id2>[\w$]+)\);)"#,
        r"|async function (?P<handler>[\w$]+)\((?P<deps>[\w$]+),(?P<target>[\w$]+),(?P<value>[\w$]+),(?P<by>[\w$]+)\)\{let\{sessionId:[\w$]+\}=[\w$]+;)",
        r#"(?:[^{}]{0,150}\$\{[\w$]+\})?[^{}]{0,700}?(?P<save>[\w$]+)\.saveSession\((?P<session>[\w$]+)\)\);let\{model:(?P<model>[\w$]+)\}=(?P<s3>[\w$]+);"#,
        r#".{0,240}?if\((?P<source2>[\w$]+)==="user"\?\((?P<s4>[\w$]+)\.fastModePressed=(?P<on2>[\w$]+),"#,
        r"(?P<s5>[\w$]+)\.fastModePressedModel=(?P<model2>[\w$]+)(?P<added>,[^;]{1,470}?)?\):(?P<s6>[\w$]+)\.query&&"
    )
);

rule!(
    session_choice,
    concat!(
        r"fastModeState:(?P<s>[\w$]+)\.fastModeState,fastModeDisabledReason:(?P<s2>[\w$]+)\.fastModeDisabledReason,",
        r"fastModeOffByCredits:(?P<s3>[\w$]+)\.fastModeOffByCredits!==void 0,",
        r"fastModeByAgent:(?P<s4>[\w$]+)\.fastModeAgentPick\?\?(?P<s5>[\w$]+)\.(?P<press>fastModePressed)",
        r"(?P<added>\?\?[^,;]{1,240})?,outputStyle:"
    )
);

// SDK 确认重新开启后，上一轮的 off 会盖住原生菜单刚提交的选择。
fn acknowledgement_edits(text: &str) -> Result<Vec<Edit>> {
    let caps = only(acknowledgement(), text, &[&["session", "s2", "s3", "s4"], &["on", "on2"]], "Fast 切换回执")?;
    let provider = only(provider(), text, &[], "Code 认证来源")?;
    let session = &caps["session"];
    let update = regex::escape(&caps["update"]);
    let call = Regex::new(&format!(
        r"\.applyFlagSettings\(\{{fastMode:(?P<on>[\w$]+)\}}\)\),(?P<s>[\w$]+)\.query===[\w$]+&&{update}\((?P<s2>[\w$]+),(?P<on2>[\w$]+)\)&&[\w$]+\.emitSessionUpdated\((?P<s3>[\w$]+)\)"
    ))?;
    only(&call, text, &[&["s", "s2", "s3"], &["on", "on2"]], "Fast 切换回执调用")?;
    // 回执函数里的参数可能遮蔽主进程模块的同名导入。
    let helper = format!("{}LocalFast", &caps["update"]);
    let predicate = format!(
        r#"function {helper}(session){{return {}.type==="3p"&&session.backend?.remoteTarget===void 0&&session.launcherAtSpawn!==!0}}"#,
        &provider["host"]
    );
    let code = format!(
        concat!(
            r#",{helper}({s})&&{s}.fastModePressed===!0&&"#,
            r#"{s}.fastModePressedModel==={s}.model&&!{s}.fastModeOffByCredits&&"#,
            r#"{s}.fastModeDisabledReason===void 0&&{s}.fastModeState==="off"&&({s}.fastModeState=void 0)"#
        ),
        helper = helper, s = session
    );
    let start = caps.get(0).unwrap().start();
    let pick = only(user_choice(), text, &[
        &["id", "id2"], &["session", "s3", "s4", "s5", "s6"], &["model", "model2"],
    ], "Fast 会话选择保存")?;
    let (receiver, session_arg, on, source) = if let Some(handler) = pick.name("handler") {
        let delegate = Regex::new(&format!(
            r#"async setFastMode\((?P<id>[\w$]+),(?P<on>[\w$]+),(?P<by>[\w$]+)="user"\)\{{let (?P<item>[\w$]+)=this\.sessions\.get\((?P<i2>[\w$]+)\);[^;]{{0,140}};return {}\(\{{[^}}]{{0,300}}saveSession:[\w$]+=>this\.saveSession\([\w$]+\)[^}}]{{0,300}}\}},(?P<item2>[\w$]+),(?P<on2>[\w$]+),(?P<by2>[\w$]+)\)\}}"#,
            regex::escape(handler.as_str())
        ))?;
        only(&delegate, text, &[&["id","i2"], &["item","item2"], &["on","on2"], &["by","by2"]], "Fast 会话选择委托")?;
        (&pick["deps"], &pick["target"], &pick["value"], &pick["by"])
    } else {
        ("this", &pick["original"], &pick["on"], &pick["source"])
    };
    ensure!(receiver == &pick["save"] && session_arg == &pick["session"]
        && on == &pick["on2"] && source == &pick["source2"], "Fast 会话保存变量不一致");
    let persist = format!(
        concat!(
            ",{helper}({s})&&(!{on}||{s}.sessionSettings?.fastMode===!1)&&",
            "({s}.sessionSettings={{...{s}.sessionSettings,fastMode:{on}?void 0:!1}},{receiver}.saveSession({s}))"
        ),
        helper = helper, s = &pick["session"], on = on, receiver = receiver
    );
    let pos = pick.name("model2").context("缺少 Fast 模型选择")?.end();
    let meta = only(session_choice(), text, &[&["s", "s2", "s3", "s4", "s5"]], "Fast 会话元数据")?;
    let at_meta = meta.name("press").context("缺少 Fast 会话元数据")?.end();
    let fallback = format!("??({helper}({s})&&{s}.sessionSettings?.fastMode===!1?!1:void 0)", s = &meta["s"]);
    if let Some(existing) = caps.name("added") {
        ensure!(existing.as_str() == code && text[..start].ends_with(&predicate), "Fast 切换回执引用不一致");
        ensure!(pick.name("added").is_some_and(|v| v.as_str() == persist)
            && meta.name("added").is_some_and(|v| v.as_str() == fallback)
            && text.matches(&helper).count() == 4, "Fast 保存选择引用不一致");
        return Ok(Vec::new());
    }
    ensure!(!text.contains(&helper) && pick.name("added").is_none() && meta.name("added").is_none(),
        "Fast 切换回执名称冲突");
    let at = caps.name("end").context("缺少 Fast 开启分支")?.end();
    Ok(vec![(start, start, predicate), (at, at, code), (pos, pos, persist), (at_meta, at_meta, fallback)])
}

pub(crate) fn acknowledgement_installed(text: &str) -> Result<bool> {
    Ok(acknowledgement_edits(text)?.is_empty())
}

pub(crate) fn patch_acknowledgement(text: &str) -> Result<String> {
    let mut edits = acknowledgement_edits(text)?;
    ensure!(!edits.is_empty(), "Fast 切换回执已更新");
    let modified = splice(text, &mut edits);
    ensure!(acknowledgement_installed(&modified)?, "Fast 切换回执回读不一致");
    Ok(modified)
}

// 认证解析完成后才能区分 Token 和 API key，不能改共享的基础环境。
fn environment_edit(text: &str) -> Result<Option<Edit>> {
    let provider = only(provider(), text, &[], "Code 认证来源")?;
    let tail = only(
        resolved_env(),
        text,
        &[&["env", "clean", "returned"]],
        "Code 会话环境返回值",
    )?;
    let at = tail.get(0).unwrap().start();
    ensure!(
        provider.get(0).unwrap().end() < at && provider["env"] == tail["env"],
        "Code 认证与会话环境不一致"
    );
    let code = format!(
        concat!(
            r#"if({e}.CLAUDE_CODE_ENTRYPOINT==="claude-desktop-3p"&&{e}.CLAUDE_CODE_PROVIDER_MANAGED_BY_HOST==="1"&&"#,
            r#"({host}.creds?.provider??{host}.configuredProvider)==="gateway"&&"#,
            r#"!{e}.CLAUDE_CODE_OAUTH_TOKEN&&!{e}.CLAUDE_CODE_SESSIONS_OAUTH_TOKEN&&"#,
            r#"{e}.CLAUDE_CODE_PROCESS_WRAPPER==null&&{e}.CLAUDE_CODE_MANAGED_SETTINGS_PATH==null&&"#,
            r#"{e}.CLAUDE_CODE_DISABLE_FAST_MODE==null&&{e}.{org}==null&&{e}.{network}==null){{"#,
            r#"if({e}.CLAUDE_CODE_HOST_AUTH_ENV_VAR==="ANTHROPIC_AUTH_TOKEN"&&{e}.ANTHROPIC_AUTH_TOKEN&&!{e}.ANTHROPIC_API_KEY)"#,
            r#"{e}.{org}="1",{keys}.add("{org}");"#,
            r#"else if({e}.CLAUDE_CODE_HOST_AUTH_ENV_VAR==="ANTHROPIC_API_KEY"&&{e}.ANTHROPIC_API_KEY&&!{e}.ANTHROPIC_AUTH_TOKEN)"#,
            r#"{e}.{network}="1",{keys}.add("{network}")}}"#
        ),
        e = &tail["env"],
        keys = &tail["keys"],
        host = &provider["host"],
        org = ORG,
        network = NETWORK
    );
    if text[..at].ends_with(&code) {
        ensure!(text.matches(&code).count() == 1, "Fast 网关设置重复");
        return Ok(None);
    }
    ensure!(
        !text.contains(ORG) && !text.contains(NETWORK),
        "Fast 网关设置已被其他代码修改"
    );
    Ok(Some((at, at, code)))
}

fn choice_edit(text: &str) -> Result<Option<Edit>> {
    let prefs = only(preference(), text, &[], "Desktop 已保存偏好")?;
    let layers = only(settings_layers(), text, &[], "Fast 会话设置层")?;
    let start = only(
        start_choice(),
        text,
        &[
            &["filtered", "filtered2"],
            &["choice", "choice2", "choice3"],
            &["input", "input2"],
        ],
        "Fast 会话启动选择",
    )?;
    let at = start.name("session").context("缺少现有会话")?.end() + "?.fastModePressed".len();
    // 恢复时 Desktop 可能省略选择，只有保存的明确开启偏好可以补入。
    let code = format!(
        concat!(
            r#"??(!{remote}&&!{launcher}&&!{restricted}&&!{session}?.fastModeOffByCredits&&"#,
            r#"{env}.CLAUDE_CODE_ENTRYPOINT==="claude-desktop-3p"&&{env}.CLAUDE_CODE_PROVIDER_MANAGED_BY_HOST==="1"&&"#,
            r#"{env}.CLAUDE_CODE_DISABLE_FAST_MODE==null&&{env}.CLAUDE_CODE_PROCESS_WRAPPER==null&&"#,
            r#"{env}.CLAUDE_CODE_MANAGED_SETTINGS_PATH==null&&{filtered}?.fastMode===void 0&&"#,
            r#"{filtered}?.fastModePerSessionOptIn==null&&{managed}?.fastMode!==!1&&{managed}?.fastModePerSessionOptIn==null&&"#,
            r#"{read}?.fastMode===!0&&/(?:^|\/)claude-(?:fable-5[-.]2|opus-5(?:[-.]5)?)(?:\[1m\])?$/i.test({model})&&"#,
            r#"await {layers}.settingsLayers({cwd}).then(x=>x.every(y=>y.settings?.fastMode!==!1&&y.settings?.fastModePerSessionOptIn==null)).catch(()=>!1)?!0:void 0)"#
        ),
        remote = &start["remote"],
        launcher = &start["launcher"],
        restricted = &start["restricted"],
        session = &start["session"],
        env = &start["env"],
        filtered = &start["filtered"],
        managed = &start["managed"],
        read = &prefs["read"],
        model = &start["model"],
        layers = &layers["layers"],
        cwd = &start["cwd"]
    );
    if let Some(existing) = start.name("added") {
        ensure!(existing.as_str() == code, "Fast 会话偏好引用不一致");
        return Ok(None);
    }
    Ok(Some((at, at, code)))
}

fn edits(text: &str) -> Result<Vec<Edit>> {
    let gateway = environment_edit(text)?;
    let choice = choice_edit(text)?;
    ensure!(
        gateway.is_some() == choice.is_some(),
        "Fast 网关与会话偏好仅更新了一部分"
    );
    Ok(gateway.into_iter().chain(choice).collect())
}

pub(crate) fn gateway_installed(text: &str) -> Result<bool> {
    Ok(edits(text)?.is_empty())
}

pub(crate) fn patch_gateway(text: &str) -> Result<String> {
    let mut changes = edits(text)?;
    ensure!(!changes.is_empty(), "Fast 网关设置已安装");
    let modified = splice(text, &mut changes);
    ensure!(gateway_installed(&modified)?, "Fast 网关设置回读不一致");
    Ok(modified)
}

#[cfg(test)]
mod tests {
    use super::super::fast_fixture::GATEWAY;
    use super::*;

    #[test]
    fn switch_acknowledgement_releases_only_a_stale_local_off_state() {
        let source = format!("{GATEWAY}{}", concat!(
            "function update(e,t){let{fastModeState:n,fastModeDisabledReason:r}=e;return t?(",
            "e.fastModeBeforeOff&&=(e.fastModeState=e.fastModeBeforeOff.state,void 0),",
            r#"e.fastModeDisabledReason==="sdk_opt_in_required"&&(e.fastModeDisabledReason=void 0)):"#,
            r#"(e.fastModeBeforeOff??={state:n},e.fastModeState="off",e.fastModeDisabledReason??="sdk_opt_in_required"),"#,
            "e.fastModeState!==n||e.fastModeDisabledReason!==r}",
            "async function push(e,t,n,r){await wait(e,t,t.applyFlagSettings({fastMode:n})),",
            "e.query===t&&update(e,n)&&r.emitSessionUpdated(e)}",
            "function metadata(e){return{fastModeState:e.fastModeState,fastModeDisabledReason:e.fastModeDisabledReason,",
            "fastModeOffByCredits:e.fastModeOffByCredits!==void 0,fastModeByAgent:e.fastModeAgentPick??e.fastModePressed,outputStyle:e.outputStyle}}",
            r#"class Host{async setFastMode(id,value,by="user"){let x=this.sessions.get(id);"#,
            r#"x.pending&&(x.pending.options.fastMode=value,this.saveSession(x));let{model:m}=x;"#,
            r#"if(by==="user"?(x.fastModePressed=value,x.fastModePressedModel=m):x.query&&(x.fastModePressed=void 0),!x.query)return}}"#
        ));
        let patched = patch_acknowledgement(&source).unwrap();
        assert!(patch_acknowledgement(&patched).is_err());
        assert!(acknowledgement_installed(&patched.replace("update(e,n)", "update(e,t)")).is_err());
        let assertions = r#"
            const assert=require('node:assert/strict');
            let type='3p';
            const t={host:()=>({type})},wait=(_,q,p)=>p;
            const query={applyFlagSettings:async()=>{}},view={emitSessionUpdated(){}};
            const base={query,model:'fable',fastModePressedModel:'fable',backend:{},fastModeState:'off',fastModePressed:true};
            (async()=>{
                const local={...base};
                const host=new Host(),saved=[];
                host.sessions=new Map([['local',local]]);
                host.saveSession=session=>saved.push(JSON.parse(JSON.stringify(session.sessionSettings)));
                local.sessionSettings={ultracode:true};
                await host.setFastMode('local',false);
                assert.equal(metadata({sessionSettings:saved[0]}).fastModeByAgent,false);
                assert.equal(metadata({sessionSettings:saved[0],fastModePressed:true}).fastModeByAgent,true);
                assert.equal(metadata({sessionSettings:saved[0],backend:{remoteTarget:'ssh'}}).fastModeByAgent,undefined);
                await host.setFastMode('local',true);
                await host.setFastMode('local',false,'agent');
                assert.deepEqual(saved,[{ultracode:true,fastMode:false},{ultracode:true}]);
                await host.setFastMode('local',true);
                await push(local,query,true,view);
                assert.equal(local.fastModeState,undefined);
                await push(local,query,false,view);
                assert.equal(local.fastModeState,'off');
                for(const more of [{backend:{remoteTarget:'ssh'}},{fastModePressedModel:'other'},
                    {fastModeDisabledReason:'preference'},{fastModeOffByCredits:true},{fastModePressed:false},
                    {query:{}}]){
                    const current={...base,...more};
                    await push(current,query,true,view);
                    assert.equal(current.fastModeState,'off');
                }
                type='1p';
                const firstParty={...base};
                await push(firstParty,query,true,view);
                assert.equal(firstParty.fastModeState,'off');
            })().catch(err=>{console.error(err);process.exitCode=1});
        "#;
        let delegated = source.replace(
            "x.pending&&(x.pending.options.fastMode=value,this.saveSession(x));",
            concat!(
                r#"if(!x)throw Error("missing");return handle({saveSession:y=>this.saveSession(y)},x,value,by)}}"#,
                "async function handle(deps,x,value,by){let{sessionId:key}=x;",
                "x.pending&&(x.pending.options.fastMode=value,deps.saveSession(x));"
            )
        ).replace("!x.query)return}}", "!x.query)return}");
        assert!(patch_acknowledgement(&delegated.replace("deps.saveSession", "other.saveSession")).is_err());
        assert!(patch_acknowledgement(&delegated.replace("},x,value,by", "},x,by,value")).is_err());
        for script in [patched, patch_acknowledgement(&delegated).unwrap()] {
            let result = std::process::Command::new("node")
                .args(["-e", &format!("{script}\n{assertions}")]).output().unwrap();
            assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
        }
    }

    #[test]
    fn host_notice_callback_survives_selection_patch() {
        let notice = "notice=e=>{let x=this.deps.held(id),r=x&&this.deps.emitHostNoticeRow(x,e);return r&&(x.toldOnceRowUuids??=[]).push(r),x!==void 0},";
        let source = GATEWAY.replace("sdk={cwd:", &format!("{notice}sdk={{cwd:"));
        let patched = patch_gateway(&source).unwrap();
        assert!(patched.contains(notice));
        assert!(gateway_installed(&patched).unwrap());
        assert!(patch_gateway(&source.replace("emitHostNoticeRow", "unknown")).is_err());
    }

    #[test]
    fn patched_gateway_keeps_authentication_and_explicit_fast_choices() {
        let code = patch_gateway(GATEWAY).unwrap();
        let assertions = r#"
            const assert = require('node:assert/strict');
            const org='CLAUDE_CODE_SKIP_FAST_MODE_ORG_CHECK',network='CLAUDE_CODE_SKIP_FAST_MODE_NETWORK_ERRORS';
            const id=0,U={filter:x=>x},w={},D=0,O=0,k=0,A=0,N=[],E={},path='.',skip=false,m={};
            let prefs={fastMode:true},policy=[],provider='gateway';
            const t={host:()=>({getProvider:()=>null,creds:{provider}}),prefs:()=>prefs,options:()=>({})};
            const layers={settingsLayers:async()=>policy};
            const base={
                CLAUDE_CODE_ENTRYPOINT:'claude-desktop-3p',CLAUDE_CODE_PROVIDER_MANAGED_BY_HOST:'1',
                CLAUDE_CODE_HOST_AUTH_ENV_VAR:'ANTHROPIC_AUTH_TOKEN',ANTHROPIC_AUTH_TOKEN:'placeholder'
            };
            const check=(overrides,key)=>{
                const src={...base,...overrides},keys=new Set(),out=resolve({...src},keys).env;
                const expected={...src,CLAUDE_CODE_HOST_SESSION_ID:id};
                if(key)expected[key]='1';
                assert.deepEqual(out,expected);
                assert.deepEqual([...keys],key?[key]:[]);
            };
            check({},org);
            check({ANTHROPIC_AUTH_TOKEN:'',ANTHROPIC_API_KEY:'fixture',CLAUDE_CODE_HOST_AUTH_ENV_VAR:'ANTHROPIC_API_KEY'},network);
            for(const block of [
                {[org]:'0'},{[network]:'0'},{CLAUDE_CODE_DISABLE_FAST_MODE:'1'},{CLAUDE_CODE_PROCESS_WRAPPER:'host'},
                {CLAUDE_CODE_MANAGED_SETTINGS_PATH:'managed'},{CLAUDE_CODE_ENTRYPOINT:'cli'},
                {CLAUDE_CODE_PROVIDER_MANAGED_BY_HOST:'0'},{ANTHROPIC_AUTH_TOKEN:''},
                {CLAUDE_CODE_OAUTH_TOKEN:'test'},{ANTHROPIC_API_KEY:'other'},{CLAUDE_CODE_HOST_AUTH_ENV_VAR:'other'}
            ])check(block);
            provider='anthropic';check({});
            const opts={model:'claude-fable-5-2[1m]'};
            (async()=>{
                const pick=(o={},s={},managed={},...modes)=>launch({...opts,...o},s,base,{settings:managed},...modes);
                assert.equal(await pick(),true);
                assert.equal(await pick({fastMode:false}),false);
                assert.equal(await pick({},{fastModePressed:false}),false);
                assert.equal(await pick({},{sessionSettings:{fastMode:false}}),false);
                assert.equal(await pick({},{fastModeOffByCredits:true}),undefined);
                assert.equal(await pick({model:'claude-opus-4-8'}),undefined);
                assert.equal(await pick({model:'anthropic/claude-opus-5-5'}),true);
                for(const mode of [[{kind:'ssh'}],[{kind:'wsl'}],[null,true],[null,false,true]]){
                    assert.equal(await pick({},{},{},...mode),undefined);
                }
                for(const restriction of [{fastMode:false},{fastModePerSessionOptIn:true}]){
                    assert.equal(await pick({},{},restriction),undefined);
                    policy=[{settings:restriction}];assert.equal(await pick(),undefined);policy=[];
                }
                prefs={fastMode:false};
                assert.equal(await pick(),undefined);
                assert.equal(await pick({fastMode:true}),true);
                prefs={fastMode:true};
                layers.settingsLayers=async()=>{throw Error('unreadable')};
                assert.equal(await pick(),undefined);
            })().catch(err=>{console.error(err);process.exitCode=1});
        "#;
        let result = std::process::Command::new("node")
            .args(["-e", &format!("{code}\n{assertions}")])
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }

    #[test]
    fn gateway_rejects_changed_names_duplicate_and_incomplete_patches() {
        assert!(!gateway_installed(GATEWAY).unwrap());
        assert!(patch_gateway(&GATEWAY.replace("spawnEnv:local", "other:local")).is_err());
        assert!(patch_gateway(&GATEWAY.replace("delete env[", "delete other[")).is_err());
        assert!(patch_gateway(&GATEWAY.repeat(2)).is_err());
        let code = patch_gateway(GATEWAY).unwrap();
        assert!(gateway_installed(&code).unwrap());
        assert!(patch_gateway(&code).is_err());
        assert!(gateway_installed(&code.replace("!restricted&&", "!different&&")).is_err());
        assert!(gateway_installed(&code.replace("keys.add(", "old.add(")).is_err());
        let mut partial = GATEWAY.to_owned();
        let (pos, _, insert) = environment_edit(GATEWAY).unwrap().unwrap();
        partial.insert_str(pos, &insert);
        assert!(gateway_installed(&partial).is_err());
    }
}
