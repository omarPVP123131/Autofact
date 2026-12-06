#!/usr/bin/env python3
from pathlib import Path
import tempfile
import unittest
import check_layers as layers
class Boundaries(unittest.TestCase):
    def setUp(self):
        self.tmp=tempfile.TemporaryDirectory();self.addCleanup(self.tmp.cleanup);self.root=Path(self.tmp.name)
        for name in ('autofact-core','autofact-net'):
            p=self.root/'crates'/name;p.mkdir(parents=True);(p/'Cargo.toml').write_text('[package]\nname="test"\n[dependencies]\n');(p/'src').mkdir();(p/'src'/'lib.rs').write_text('// independent\n')
        for n in (*layers.VIEW_SLICE,*layers.APPLICATION_SLICES):
            p=self.root/n;p.parent.mkdir(parents=True,exist_ok=True);p.write_text('// contract\n')
    def test_clean_contract(self):self.assertEqual(layers.validate(self.root),[])
    def test_own_crate_import_in_binary_is_allowed(self):
        for name in ('autofact-core','autofact-net'):
            p=self.root/'crates'/name/'src/bin/tool.rs';p.parent.mkdir();p.write_text('use '+name.replace('-','_')+'::Contract;')
        self.assertEqual(layers.validate(self.root),[])
    def test_reverse_manifest_dependency_rejected(self):
        p=self.root/'crates/autofact-core/Cargo.toml';p.write_text(p.read_text()+'autofact-net={path="../autofact-net"}\n');self.assertTrue(layers.validate(self.root))
    def test_view_cannot_bypass_contract(self):
        (self.root/layers.VIEW_SLICE[0]).write_text('crate::native_lan::queue();');self.assertTrue(layers.validate(self.root))
    def test_journal_cannot_depend_on_transport(self):
        (self.root/'crates/autofact-render/src/action_feedback.rs').write_text('use autofact_net::Command;');self.assertTrue(layers.validate(self.root))
    def test_startup_observer_cannot_import_transport(self):
        (self.root/'crates/autofact-render/src/startup_guide.rs').write_text('use autofact_net::Packet;');self.assertTrue(layers.validate(self.root))
    def test_placement_query_cannot_import_transport(self):
        (self.root/'crates/autofact-render/src/placement_preview.rs').write_text('use autofact_net::Packet;');self.assertTrue(layers.validate(self.root))
    def test_inspector_navigation_cannot_import_transport(self):
        (self.root/'crates/autofact-render/src/desktop/inspector_navigation.rs').write_text('use autofact_net::Packet;');self.assertTrue(layers.validate(self.root))
    def test_machine_signal_cannot_import_transport(self):
        (self.root/'crates/autofact-render/src/machine_signal.rs').write_text('use autofact_net::Packet;');self.assertTrue(layers.validate(self.root))
    def test_inventory_queue_cannot_import_transport(self):
        (self.root/'crates/autofact-render/src/desktop/craft_queue.rs').write_text('use autofact_net::Packet;');self.assertTrue(layers.validate(self.root))
    def test_inspector_collection_cannot_import_transport(self):
        (self.root/'crates/autofact-render/src/desktop/inspector_collection.rs').write_text('use autofact_net::Command;');self.assertTrue(layers.validate(self.root))
    def test_source_cross_dependency_rejected(self):
        (self.root/'crates/autofact-net/src/lib.rs').write_text('use autofact_core::World;');self.assertTrue(layers.validate(self.root))
if __name__=='__main__':unittest.main()
