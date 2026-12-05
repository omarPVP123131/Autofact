#!/usr/bin/env python3
"""Two real native processes, UDP discovery, shared building and local-save isolation.
Uses X11 OS input and the read-only QA bridge; not two physical computers.
"""
from pathlib import Path
import os, json, hashlib, subprocess as sp, tempfile, time, traceback
from native_pilot import Pilot
ROOT=Path(__file__).resolve().parents[2]
OUT=Path(os.environ.get('AUTOFACT_TEST_OUTPUT',ROOT/'pruebas-nativas/lan')).resolve()
OUT.mkdir(parents=True,exist_ok=True)
assert not any(OUT.iterdir()),'Use a fresh output directory'
BIN=Path(os.environ.get('AUTOFACT_TEST_EXECUTABLE',ROOT/'target/release/autofact')).resolve()
CPU=os.environ.get('AUTOFACT_TEST_CPU')=='1'
checks=[]
class NamedPilot(Pilot):
    def window(self):return self.win

def check(name,value):
    assert value,name
    checks.append(name)
    with (OUT/'checks.jsonl').open('a') as f:f.write(json.dumps(dict(check=name,passed=True))+'\n')
def ids(env):
    p=sp.run(['xdotool','search','--onlyvisible','--name','^Autofact'],env=env,capture_output=True,text=True)
    return set(p.stdout.splitlines())
def settle(p):
    p.focus();p.refresh();p.refresh()
def reveal(p,action,up=False):
    # Inspector sections below the fold are reached with actual OS wheel input.
    for _ in range(24):
        if any(h['action']==action and h['enabled'] for h in p.state()['hits']):return
        p.move(650,500);p.cmd('xdotool','click','4' if up else '5');p.refresh();p.refresh()
    raise AssertionError(('Inspector action not visible',action))

def close(p,game):
    if game.poll() is not None:return
    settle(p)
    if not any(h['action']=='Lifecycle(RequestExit)' for h in p.state()['hits']):p.click('System')
    p.exit_click('Lifecycle(RequestExit)',game)
    if game.poll() is None:
        p.wait(lambda s:s['screen']=='ConfirmExit')
        p.exit_click('Lifecycle(DiscardExit)',game)
    check('clean_exit_zero',game.wait(20)==0)

with tempfile.TemporaryDirectory(prefix='autofact-lan-ui-') as tmp:
    tmp=Path(tmp);games=[];pilots=[];logs=[]
    try:
        for name,fixture in [('host','# Autofact save v11\nCONFIG require_power 0\nCONFIG require_veins 0\nVEIN 10 10 ore\nSMELTER2 6 4 E auto none 60 0 0 0 0\nSMELTER2 14 4 E auto none 60 0 0 0 0\nBACKPACK 0 12 0 0 0 0 0 0 0\nBELT 13 8 E none 0\nBELT 14 8 E plate 0.4\nPOD_CARGO 0 0 20 0 0 0 3\n'),('guest','# Autofact save v11\nCONFIG require_power 0\nCONFIG require_veins 0\nSMELTER2 4 4 E auto none 60 0 0 3 0\n')]:
            env=dict(os.environ,AUTOFACT_DATA_DIR=str(tmp/name/'data'),AUTOFACT_QA_DIR=str(tmp/name/'qa'),LIBGL_ALWAYS_SOFTWARE='1')
            f=tmp/(name+'.map');f.write_text(fixture)
            sp.run([str(BIN),'--import-legacy',str(f)],env=env,check=True,capture_output=True)
            before=ids(env);log=(OUT/(name+'.log')).open('w');logs.append(log)
            game=sp.Popen([str(BIN),*(['--cpu']if CPU else [])],env=env,stdout=log,stderr=log);games.append(game)
            p=NamedPilot(tmp/name/'qa',env);p.wait(lambda s:s['screen']=='Start',60)
            added=ids(env)-before;assert len(added)==1,added;p.win=added.pop();pilots.append(p)
            p.cmd('xdotool','windowmove',p.win,'0' if name=='host' else '1150','0')
            settle(p);p.key('F9');p.wait(lambda s:s['screen']=='Playing');p.key('space');p.wait(lambda s:s['paused'])
            if name=='host' and p.state()['build_mode']=='Sandbox':p.key('m')
        host,guest=pilots;original=guest.state()['world_signature']
        guest_save=tmp/'guest'/'data'/'autofact.map';save_bytes=guest_save.read_bytes()
        settle(host);host.click('System');host.click('LanHost');host.wait(lambda s:s['lan_host']);host.key('Escape')
        settle(guest);guest.click('System');guest.click('LanScan')
        guest.wait(lambda s:any(h['action']=='LanJoin(0)' and h['enabled'] for h in s['hits']),20)
        guest.shot(OUT/'discovery.png');guest.click('LanJoin(0)')
        guest.wait(lambda s:s['lan_client'] and s['remote_engineer'] is not None,20)
        host.wait(lambda s:s['remote_engineer'] is not None,20)
        check('udp_discovery_and_tcp_join',True)
        check('distinct_engineers',guest.state()['player']!=host.state()['player'])
        guest.wait(lambda s:s['lan_rtt_ms'] is not None,15)
        check('latency_measured_for_current_connection',True)
        guest.key('Escape')
        guide_before=guest.state();guest.click('StartupToggle')
        check('guest_can_open_startup_guide_without_counting_loaded_stock',guest.state()['startup_guide']['expanded'] and guest.state()['startup_guide']['done']==[False]*4)
        guest.click('StartupFocus');check('guest_startup_focus_only_moves_camera',guest.state()['player']==guide_before['player'] and guest.state()['world_signature']==guide_before['world_signature'])
        guest.shot(OUT/'guest-startup-guide.png');guest.click('StartupToggle');guest.click('Focus')
        guest.click('Tool(0)')
        probe=next(p for p in guest.state()['construction_probes'] if p['cell']==[6,4])
        before_hover=guest.state();guest.move(*map(int,probe['screen']))
        guest.wait(lambda s:s.get('hovered_machine_signal')is not None)
        check('guest_hover_signal_reads_installed_replica_without_opening_inspector',guest.state()['hovered_machine_signal']['label']=='Falta mineral de entrada'and guest.state()['inspector_selection']is None)
        check('guest_hover_signal_never_changes_factory_player_or_inventory',guest.state()['world_signature']==before_hover['world_signature']and guest.state()['player']==before_hover['player']and guest.state()['shared_inventory']==before_hover['shared_inventory'])
        guest.point(*map(int,probe['screen']))
        guest.wait(lambda s:any(h['action']=='Command(17)' for h in s['hits']))
        guest.click('Command(17)');guest.wait(lambda s:s['lan_selected_settings'].get('3')==2)
        host.wait(lambda s:s['world_signature']==guest.state()['world_signature'])
        check('guest_smelter_mode_authoritative_and_replicated',True)
        reveal(guest,'Direction(3)');guest.click('Direction(3)');guest.wait(lambda s:s['lan_selected_settings'].get('1')==0)
        host.wait(lambda s:s['world_signature']==guest.state()['world_signature'])
        check('guest_absolute_orientation_uses_ui_north_not_east',True)
        reveal(guest,'Command(36)',up=True);guest.click('Command(36)');guest.wait(lambda s:s['lan_selected_settings'].get('6')==0)
        host.wait(lambda s:s['world_signature']==guest.state()['world_signature'])
        check('guest_machine_pause_is_shared_not_factory_pause',host.state()['paused'])
        guest.shot(OUT/'guest-machine-settings.png')
        # Real inspector controls, one atomic paste, no material copy.
        reveal(guest,'CopyConfiguration',up=True);guest.click('CopyConfiguration')
        before_switch=guest.state();host_before=host.state()['world_signature']
        reveal(guest,'InspectorNeighbor(true)',up=True);guest.click('InspectorNeighbor(true)')
        guest.wait(lambda s:s.get('inspector_selection')==[14,4])
        check('guest_inspector_switch_is_local_no_factory_camera_player_or_inventory_change',guest.state()['world_signature']==before_switch['world_signature'] and host.state()['world_signature']==host_before and guest.state()['camera']==before_switch['camera'] and guest.state()['player']==before_switch['player'] and guest.state()['shared_inventory']==before_switch['shared_inventory'])
        check('guest_inspector_switch_preserves_copied_configuration',guest.state()['copied_configuration']==before_switch['copied_configuration'])
        guest.wait(lambda s:s['lan_selected_settings'].get('3')==0)
        inventory=guest.state()['shared_inventory']
        reveal(guest,'PasteConfiguration');guest.click('PasteConfiguration')
        guest.wait(lambda s:s['lan_selected_settings'].get('3')==2 and s['lan_selected_settings'].get('6')==0)
        host.wait(lambda s:s['world_signature']==guest.state()['world_signature'])
        check('guest_atomic_paste_copies_mode_and_enabled_together',True)
        check('guest_paste_copies_orientation_and_preserves_shared_inventory',
              guest.state()['lan_selected_settings'].get('1')==0 and guest.state()['shared_inventory']==inventory)
        guest.shot(OUT/'guest-pasted-settings.png')
        guest.key('Escape');guest.key('space');check('guest_cannot_toggle_host_pause',guest.state()['paused'] and host.state()['paused'])
        guest.key('1');probe=next(p for p in guest.state()['placement_probes'] if p['cell']==[10,4]);guest.move(*map(int,probe['screen']));guest.wait(lambda s:s['placement']=='OK')
        before=host.state()['entities'];guest.point(*map(int,probe['screen']))
        host.wait(lambda s:s['entities']==before+1);guest.wait(lambda s:s['entities']==before+1)
        check('guest_construction_authoritative',host.state()['world_signature']==guest.state()['world_signature'])
        settle(host);host.key('1');probe=next(p for p in host.state()['placement_probes'] if p['cell']==[8,6]);host.point(*map(int,probe['screen']))
        guest.wait(lambda s:s['entities']==before+2);check('host_construction_replicated',host.state()['world_signature']==guest.state()['world_signature'])
        # One buffered guest route, real down/held/up; no speculative placement.
        settle(guest);guest.key('1');guest.click('BeltRouteMode')
        check('guest_can_enable_route_mode',guest.state()['belt_route_mode'])
        def route_point(cell):
            s=guest.state()
            return next(p['screen'] for p in s['construction_probes']+s['world_targets'] if p['cell']==list(cell))
        def drag_route(start,end):
            guest.move(*map(int,route_point(start)));guest.cmd('xdotool','mousedown','1')
            guest.wait(lambda s:s['belt_route'] is not None)
            guest.move(*map(int,route_point(end)))
            return guest.wait(lambda s:s['belt_route'] is not None and s['belt_route']['end']==list(end))
        snapshot=host.state()['world_signature'];entities=host.state()['entities']
        plates=host.state()['shared_inventory']['backpack'][1]
        try:
            held=drag_route((6,8),(10,8))
            check('guest_route_preview_contains_five_cells_and_exact_budget',len(held['belt_route']['cells'])==5 and held['belt_route']['error'] is None and held['build_mode']=='Cost')
            check('held_guest_route_does_not_mutate_either_factory',held['world_signature']==snapshot and host.state()['world_signature']==snapshot)
            guest.shot(OUT/'guest-route-preview.png')
        finally:guest.cmd('xdotool','mouseup','1')
        guest.wait(lambda s:s['belt_route'] is None)
        host.wait(lambda s:s['entities']==entities+5)
        guest.wait(lambda s:s['entities']==entities+5 and s['world_signature']==host.state()['world_signature'])
        check('guest_route_authority_builds_all_five_and_charges_exactly_five',host.state()['shared_inventory']['backpack'][1]==plates-5)
        feedback=guest.wait(lambda s:s.get('belt_action_feedback') is not None and s['belt_action_feedback']['phase']=='Applied')['belt_action_feedback']
        build_ticket=feedback['id']
        check('build_result_names_its_ticket_count_and_authoritative_charge',feedback['kind']=='Build' and '5 cintas colocadas' in feedback['detail'] and 'Materiales cobrados: 5 Placa de Hierro' in feedback['detail'])
        guest.shot(OUT/'guest-route-applied.png')
        snapshot=host.state()['world_signature']
        try:
            held=drag_route((6,8),(12,8))
            check('occupied_guest_route_preview_rejects_existing_belts',held['belt_route']['blocked']==5 and held['belt_route']['error'] is not None)
        finally:guest.cmd('xdotool','mouseup','1')
        guest.wait(lambda s:s['belt_route'] is None);guest.refresh();guest.refresh()
        check('rejected_guest_route_never_appends_partial_tail_or_spends',host.state()['world_signature']==snapshot and guest.state()['world_signature']==snapshot)
        guest.click('BeltRouteMode')
        guest.key('x');guest.click('BeltRemovalMode')
        snapshot=host.state()['world_signature'];entities=host.state()['entities']
        plates=host.state()['shared_inventory']['backpack'][1]
        try:
            held=drag_route((6,8),(10,8))
            check('guest_removal_preview_is_read_only_and_full_route_valid',held['belt_route']['error'] is None and host.state()['world_signature']==snapshot and held['world_signature']==snapshot)
            guest.shot(OUT/'guest-removal-preview.png')
            guest.key('Escape')
        finally:guest.cmd('xdotool','mouseup','1')
        guest.wait(lambda s:s['belt_route'] is None)
        check('cancelled_guest_removal_keeps_factory_and_materials',host.state()['world_signature']==snapshot)
        try:
            held=drag_route((6,8),(10,8))
            check('guest_removal_second_preview_still_has_five',len(held['belt_route']['cells'])==5 and held['belt_route']['error'] is None)
        finally:guest.cmd('xdotool','mouseup','1')
        guest.wait(lambda s:s['belt_route'] is None)
        host.wait(lambda s:s['entities']==entities-5)
        guest.wait(lambda s:s['entities']==entities-5 and s['world_signature']==host.state()['world_signature'])
        check('host_removes_all_five_empty_belts_and_refunds_exactly_five',host.state()['shared_inventory']['backpack'][1]==plates+5)
        feedback=guest.wait(lambda s:s.get('belt_action_feedback') is not None and s['belt_action_feedback']['kind']=='Remove' and s['belt_action_feedback']['phase']=='Applied')['belt_action_feedback']
        check('removal_result_has_new_ticket_and_exact_authoritative_refund',feedback['id']>build_ticket and '5 cintas retiradas' in feedback['detail'] and 'Materiales devueltos: 5 Placa de Hierro' in feedback['detail'])
        guest.shot(OUT/'guest-removal-applied.png')
        snapshot=host.state()['world_signature']
        try:
            held=drag_route((13,8),(14,8))
            check('loaded_belt_rejects_entire_removal_preview',held['belt_route']['blocked']==1 and held['belt_route']['error'] is not None)
        finally:guest.cmd('xdotool','mouseup','1')
        guest.wait(lambda s:s['belt_route'] is None);guest.refresh();guest.refresh()
        check('loaded_belt_rejection_never_removes_empty_neighbor_or_refunds',host.state()['world_signature']==snapshot and guest.state()['world_signature']==snapshot)
        guest.shot(OUT/'guest-removal-loaded-rejected.png')
        guest.click('BeltRemovalMode')
        guest.click('System');guest.shot(OUT/'guest-belt-result-history.png');guest.key('Escape')
        settle(guest);p0=guest.state()['player'];h0=host.state()['player'];guest.key('d')
        guest.wait(lambda s:s['player']!=p0);check('independent_movement',host.state()['player']==h0 and host.state()['remote_engineer'] is not None)
        guest.wait(lambda s:s['lan_metrics']['delta']>0 and s['lan_metrics']['rx_bytes']>0)
        host.wait(lambda s:s['lan_metrics']['tx_bps']>0 and s['lan_metrics']['serialize_us']>0)
        check('measured_tcp_bytes_and_partial_sync',True)
        guest.key('i');guest.wait(lambda s:any(h['action']=='Command(33)' and h['enabled'] for h in s['hits']))
        guest.click('Command(33)');guest.wait(lambda s:sum(s['shared_inventory']['cargo'])==0)
        host.wait(lambda s:s['shared_inventory']==guest.state()['shared_inventory'])
        check('guest_claims_shared_cargo_authoritatively',True)
        before_bag=guest.state()['shared_inventory']['backpack']
        actions=[h['action'] for h in guest.state()['hits'] if h['action'].startswith('Craft(') and h['enabled']]
        assert actions,'fixture must offer a visible affordable craft'
        guest.click(actions[0]);guest.wait(lambda s:s['shared_inventory']['craft_jobs']>0)
        host.wait(lambda s:s['shared_inventory']==guest.state()['shared_inventory'])
        check('guest_shared_craft_reserves_on_host',guest.state()['shared_inventory']['backpack']!=before_bag)
        reveal(guest,'Cancel(0)');guest.click('Cancel(0)');guest.wait(lambda s:s['shared_inventory']['craft_jobs']==0)
        host.wait(lambda s:s['shared_inventory']==guest.state()['shared_inventory'])
        check('guest_cancel_refunds_shared_materials_once',guest.state()['shared_inventory']['backpack']==before_bag)
        guest.key('Escape')
        guest.key('t');guest.wait(lambda s:any(h['action']=='Research(0)' and h['enabled'] for h in s['hits']))
        guest.click('Research(0)');reveal(guest,'StartResearch');guest.click('StartResearch')
        guest.wait(lambda s:s['shared_research']['active']==0)
        host.wait(lambda s:s['shared_research']==guest.state()['shared_research'])
        check('guest_research_project_authoritative',True)
        reveal(guest,'Command(27)',up=True);guest.click('Command(27)')
        guest.wait(lambda s:s['shared_research']['pod_modules']==3)
        host.wait(lambda s:s['shared_research']==guest.state()['shared_research'])
        check('guest_loads_research_modules_without_local_tick',guest.state()['shared_research']['progress']==[0,0,0,0] and host.state()['paused'])
        reveal(guest,'Command(35)');guest.click('Command(35)');guest.wait(lambda s:s['shared_research']['active'] is None)
        check('guest_can_stop_project_without_losing_loaded_modules',guest.state()['shared_research']['pod_modules']==3)
        check('ready_state_after_canonical_publication',guest.state()['lan_sync_state']=='Listo')
        guest.shot(OUT/'guest-research.png');guest.key('Escape')
        guest.key('F5');check('guest_cannot_overwrite_local_slot',guest_save.read_bytes()==save_bytes)
        guest.shot(OUT/'guest-coop.png');host.shot(OUT/'host-coop.png')
        guest.click('System');guest.click('LanLeave');guest.wait(lambda s:not s['lan_client'])
        check('leave_restores_exact_local_factory',guest.state()['world_signature']==original and guest_save.read_bytes()==save_bytes)
        host.wait(lambda s:s['remote_engineer'] is None,10)
        guest.click('LanManual');guest.text('127.0.0.1');guest.key('Return')
        guest.wait(lambda s:s['lan_client'] and s['remote_engineer'] is not None,15);check('manual_ip_fallback_reconnects',True)
        guest.key('Escape');settle(host);host.click('System');host.click('LanLeave')
        guest.wait(lambda s:not s['lan_client'],15)
        check('host_disconnect_restores_guest_without_writing',guest.state()['world_signature']==original and guest_save.read_bytes()==save_bytes)
        settle(guest);guest.click('System');guest.click('LanRetry')
        guest.wait(lambda s:not s['lan_client'] and s['lan_can_retry'],15)
        check('failed_retry_restores_local_without_writing',guest.state()['world_signature']==original and guest_save.read_bytes()==save_bytes)
        settle(host);host.click('LanHost');host.wait(lambda s:s['lan_host'])
        settle(guest);guest.click('LanRetry');guest.wait(lambda s:s['lan_client'] and s['remote_engineer'] is not None,15)
        check('retry_button_rejoins_same_endpoint',True)
        guest.wait(lambda s:s['lan_rtt_ms'] is not None,15)
        check('retry_gets_fresh_snapshot_without_replaying_commands',guest.state()['world_signature']==host.state()['world_signature'])
        guest.shot(OUT/'reconnected.png')
        for p,g in zip(pilots,games):close(p,g)
        result=dict(passed=True,checks=checks,binary_sha256=hashlib.sha256(BIN.read_bytes()).hexdigest(),backend='CPU'if CPU else 'OpenGL Mesa',limits=['two processes on one Linux sandbox, not two physical PCs','no physical audio listening or Windows firewall validation'])
        (OUT/'resultados.json').write_text(json.dumps(result,ensure_ascii=False,indent=2));print(json.dumps(result,ensure_ascii=False))
    except Exception as error:
        print("::error::Native LAN pilot: "+repr(error).replace("%","%25").replace("\n","%0A").replace("\r","%0D"),flush=True)
        (OUT/'FALLO.txt').write_text(traceback.format_exc())
        for i,p in enumerate(pilots):
            try:(OUT/f'state-failure-{i}.json').write_text(json.dumps(p.state(),ensure_ascii=False,indent=2));p.shot(OUT/f'failure-{i}.png')
            except Exception:pass
        raise
    finally:
        for g in games:
            if g.poll() is None:g.terminate();g.wait(15)
        for log in logs:log.close()
