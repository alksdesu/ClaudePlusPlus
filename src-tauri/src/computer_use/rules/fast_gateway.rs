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
        r#"(?P<added>\?\?\(.+?\))?,[\w$]+=\{cwd:(?P<cwd>[\w$]+),model:(?P<model>![\w$]+&&(?P<input2>[\w$]+)\.model\|\|[\w$]+\.send\|\|"default"),"#,
        r#"[^;]{0,210}?managedSettings:(?P<managed>[\w$]+\.settings),settings:\{\.\.\.(?P<filtered2>[\w$]+),"#,
        r#"[^;]{0,100}?\.\.\.(?P<choice2>[\w$]+)!==void 0&&\{fastMode:(?P<choice3>[\w$]+)\},"#,
        r#"[^;]{0,340}?cliRunsOnThisHost:(?P<remote>[\w$]+)===void 0,(?:handOver:[\w$]+,)?spawnEnv:(?P<env>[\w$]+),surface:"code""#
    )
);

const ORG: &str = "CLAUDE_CODE_SKIP_FAST_MODE_ORG_CHECK";
const NETWORK: &str = "CLAUDE_CODE_SKIP_FAST_MODE_NETWORK_ERRORS";
type Edit = (usize, usize, String);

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
