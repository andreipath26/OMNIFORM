#!/usr/bin/env python3
"""Static contracts for the production desktop UX boundary."""

from pathlib import Path
import unittest


ROOT = Path(__file__).resolve().parents[1]
APP = ROOT / "desktop" / "app"
SPIKE = ROOT / "desktop" / "spike"


class DesktopUxContract(unittest.TestCase):
    def test_onboarding_privacy_and_dependency_guidance_are_real(self):
        header = (APP / "JobController.h").read_text(encoding="utf-8")
        source = (APP / "JobController.cpp").read_text(encoding="utf-8")
        qml = (APP / "Main.qml").read_text(encoding="utf-8")
        for token in ("firstRun", "completeOnboarding", "dependencyGuidance", "privacyExplanation"):
            self.assertIn(token, header + source + qml)
        self.assertIn("firstRunOnboarding", qml)
        self.assertIn("onboardingComplete", source)

    def test_plugin_lifecycle_has_compatibility_and_permission_review(self):
        header = (APP / "JobController.h").read_text(encoding="utf-8")
        source = (APP / "JobController.cpp").read_text(encoding="utf-8")
        qml = (APP / "Main.qml").read_text(encoding="utf-8")
        for token in ("discoverPlugins", "pluginCompatibility", "pluginPermissions", "upgradePlugin"):
            self.assertIn(token, header + source + qml)
        self.assertIn("Install / upgrade", qml)
        self.assertIn("permission", qml.lower())

    def test_workflow_and_settings_migrations_are_exposed(self):
        source = (APP / "JobController.cpp").read_text(encoding="utf-8")
        qml = (APP / "Main.qml").read_text(encoding="utf-8")
        self.assertIn('schema_version"), 2', source)
        self.assertIn("migrateWorkflow", source + qml)
        self.assertIn("settingsMigrationStatus", source + qml)

    def test_spike_is_only_a_compatibility_boundary(self):
        cmake = (SPIKE / "CMakeLists.txt").read_text(encoding="utf-8")
        readme = (SPIKE / "README.md").read_text(encoding="utf-8")
        self.assertIn("../app/main.cpp", cmake)
        self.assertIn("../app/JobController.cpp", cmake)
        self.assertIn("no duplicate controller or QML", readme)
        for legacy in ("JobController.cpp", "JobController.h", "Main.qml", "main.cpp"):
            self.assertFalse((SPIKE / legacy).exists(), legacy)

    def test_image_undo_restores_redactions_with_crop_state(self):
        qml = (APP / "Main.qml").read_text(encoding="utf-8")
        self.assertIn("function imageState()", qml)
        self.assertIn("redactionRects: redactionRects", qml)
        self.assertIn("redactionRects = state.redactionRects || []", qml)
        self.assertIn("shell.redactionRects = shell.redactionRects.concat([redaction])", qml)


if __name__ == "__main__":
    unittest.main()
